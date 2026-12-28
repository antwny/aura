use std::collections::BTreeMap;
use std::time::Duration;

use cosmic::iced::widget::image::Handle as ImageHandle;
use futures::future::join_all;
use futures::StreamExt;
use serde::Deserialize;

pub type AvatarHandle = ImageHandle;

pub const REPOSITORY_API: &str = "https://api.github.com/repos/antwny/aura";
pub const CONTRIBUTORS_GRAPH_URL: &str = "https://github.com/antwny/aura/graphs/contributors";
/// How many people GitHub hands back in one page of contributors.
const PAGE_SIZE: usize = 100;
/// How many pages of contributors a load reads at most.
const MAX_PAGES: usize = 10;
/// How many GitHub pages may be requested at the same time.
const PAGE_CONCURRENCY: usize = 4;
/// How long a request waits on GitHub before giving up.
const TIMEOUT: Duration = Duration::from_secs(20);
/// The size GitHub is asked to scale avatars to.
const AVATAR_SIZE: u32 = 96;
/// How many people appear in the top row of the About screen.
pub const TOP_CONTRIBUTORS: usize = 5;
/// How many overlapping faces represent everyone outside the top row.
pub const EXTRA_FACES: usize = 6;
/// The top row plus the overlapping faces underneath it.
pub const AVATAR_LOADS: usize = TOP_CONTRIBUTORS + EXTRA_FACES;
/// How far each face in the extra-avatar stack tucks under the previous one.
pub const FACE_OVERLAP: f32 = 0.3;
const MAX_AVATAR_BYTES: usize = 2 * 1024 * 1024;

/// A person who contributed to Aura, as GitHub knows them.
#[derive(Clone)]
pub struct Contributor {
    pub login: String,
    pub avatar_url: String,
    pub profile_url: String,
    pub avatar: Option<ImageHandle>,
}

impl std::fmt::Debug for Contributor {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Contributor")
            .field("login", &self.login)
            .field("avatar_url", &self.avatar_url)
            .field("profile_url", &self.profile_url)
            .field("avatar", &self.avatar.is_some())
            .finish()
    }
}

/// Session cache for the contributors list. A failed load stays failed until
/// the application is launched again.
#[derive(Default)]
pub enum ContributorsState {
    #[default]
    Idle,
    Loading,
    Loaded(Vec<Contributor>),
    Empty,
    Failed,
}

impl ContributorsState {
    pub fn should_start(&self) -> bool {
        matches!(self, Self::Idle)
    }
}

#[derive(Deserialize)]
struct Account {
    login: String,
    avatar_url: String,
    html_url: String,
    #[serde(rename = "type", default)]
    kind: String,
}

impl Account {
    fn is_human(&self) -> bool {
        self.kind.eq_ignore_ascii_case("User")
            && !self.login.to_ascii_lowercase().ends_with("[bot]")
    }

    fn into_contributor(self) -> Contributor {
        let separator = if self.avatar_url.contains('?') {
            '&'
        } else {
            '?'
        };
        Contributor {
            login: self.login,
            avatar_url: format!("{}{separator}s={AVATAR_SIZE}", self.avatar_url),
            profile_url: self.html_url,
            avatar: None,
        }
    }
}

fn filter_accounts(accounts: Vec<Account>) -> Vec<Contributor> {
    accounts
        .into_iter()
        .filter(Account::is_human)
        .map(Account::into_contributor)
        .collect()
}

fn contributors_url(page: u32) -> String {
    format!("{REPOSITORY_API}/contributors?per_page={PAGE_SIZE}&page={page}")
}

#[derive(Debug, Default, PartialEq, Eq)]
struct PageLinks {
    next: Option<String>,
    last_page: Option<u32>,
}

fn page_number_from_url(url: &str) -> Option<u32> {
    let (_, query) = url.split_once('?')?;
    query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key == "page").then(|| value.parse::<u32>().ok()).flatten()
    })
}

/// Reads the `rel="next"` and `rel="last"` entries of a GitHub `Link` header.
fn parse_page_links(header: &str) -> PageLinks {
    let mut links = PageLinks::default();
    for part in header.split(',') {
        let part = part.trim();
        let Some(start) = part.find('<') else {
            continue;
        };
        let Some(end_offset) = part[start..].find('>') else {
            continue;
        };
        let url = &part[start + 1..start + end_offset];
        let rest = &part[start + end_offset + 1..];
        let rel = rest.split(';').find_map(|segment| {
            let (key, value) = segment.trim().split_once('=')?;
            key.trim()
                .eq_ignore_ascii_case("rel")
                .then(|| value.trim().trim_matches('"'))
        });
        let Some(rel) = rel else { continue };
        let is_rel = |name: &str| rel.split_whitespace().any(|value| value == name);
        if is_rel("next") {
            links.next = Some(url.to_string());
        } else if is_rel("last") {
            links.last_page = page_number_from_url(url);
        }
    }
    links
}

async fn get_page(
    client: &reqwest::Client,
    url: &str,
) -> Result<(Vec<Account>, PageLinks), String> {
    let response = client
        .get(url)
        .header("User-Agent", "Aura")
        .header("Accept", "application/vnd.github+json")
        .timeout(TIMEOUT)
        .send()
        .await
        .map_err(|error| {
            if error.is_timeout() {
                "GitHub no respondió a tiempo".to_string()
            } else {
                format!("No se pudo conectar con GitHub: {error}")
            }
        })?;

    let status = response.status();
    if !status.is_success() {
        return Err(if matches!(status.as_u16(), 403 | 429) {
            format!("GitHub limitó las solicitudes (HTTP {})", status.as_u16())
        } else {
            format!("GitHub respondió HTTP {}", status.as_u16())
        });
    }

    let links = response
        .headers()
        .get("link")
        .and_then(|value| value.to_str().ok())
        .map(parse_page_links)
        .unwrap_or_default();
    let accounts = response
        .json::<Vec<Account>>()
        .await
        .map_err(|error| format!("No se pudo leer la respuesta de GitHub: {error}"))?;
    Ok((accounts, links))
}

async fn fetch_contributors(client: &reqwest::Client) -> Result<Vec<Contributor>, String> {
    let (first, links) = get_page(client, &contributors_url(1)).await?;
    let first_count = first.len();
    let mut pages: BTreeMap<u32, Vec<Account>> = BTreeMap::new();
    pages.insert(1, first);
    let more = links.next.is_some() || first_count == PAGE_SIZE;
    if more && MAX_PAGES > 1 {
        if let Some(last) = links.last_page {
            // GitHub's Link header already tells us how many pages exist, so
            // fetch them in both directions at once (bounded concurrency) while
            // keeping the original page order.
            let last = last.clamp(1, MAX_PAGES as u32);
            if last >= 2 {
                let futures = (2..=last).map(|page| async move {
                    let (accounts, _) = get_page(client, &contributors_url(page)).await?;
                    Ok::<(u32, Vec<Account>), String>((page, accounts))
                });
                let mut stream =
                    futures::stream::iter(futures).buffer_unordered(PAGE_CONCURRENCY);
                while let Some(result) = stream.next().await {
                    let (page, accounts) = result?;
                    pages.insert(page, accounts);
                }
            }
        } else {
            // Some proxies strip Link headers; fall back to following pages
            // one at a time, still preserving order.
            let mut next = links.next;
            let mut page = 2u32;
            while page <= MAX_PAGES as u32 {
                let url = next.take().unwrap_or_else(|| contributors_url(page));
                let (accounts, page_links) = get_page(client, &url).await?;
                let count = accounts.len();
                pages.insert(page, accounts);
                if count < PAGE_SIZE {
                    break;
                }
                next = page_links.next;
                page += 1;
            }
        }
    }

    let mut accounts = Vec::new();
    for page in 1..=MAX_PAGES as u32 {
        if let Some(mut list) = pages.remove(&page) {
            accounts.append(&mut list);
        }
    }
    Ok(filter_accounts(accounts))
}

async fn fetch_avatar(client: &reqwest::Client, url: &str) -> Result<ImageHandle, String> {
    let response = client
        .get(url)
        .header("User-Agent", "Aura")
        .timeout(TIMEOUT)
        .send()
        .await
        .map_err(|error| format!("No se pudo descargar el avatar: {error}"))?;
    if !response.status().is_success() {
        return Err(format!("Avatar HTTP {}", response.status().as_u16()));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|error| format!("No se pudo leer el avatar: {error}"))?;
    if bytes.is_empty() || bytes.len() > MAX_AVATAR_BYTES {
        return Err("Avatar vacío o demasiado grande".to_string());
    }
    if image::load_from_memory(&bytes).is_err() {
        return Err("El avatar no es una imagen válida".to_string());
    }
    Ok(ImageHandle::from_bytes(bytes.to_vec()))
}

/// Loads every contributor in GitHub contribution order. Avatars are loaded
/// separately by [`load_avatars`] so the About screen can render names and
/// initials immediately while the images arrive.
pub async fn load(client: &reqwest::Client) -> Result<Vec<Contributor>, String> {
    fetch_contributors(client).await
}

/// Picks the avatar URLs shown right away: the top row plus the overlapping
/// faces beneath it. The rest keep initials-only tiles.
pub fn avatar_urls(people: &[Contributor]) -> Vec<String> {
    people
        .iter()
        .take(AVATAR_LOADS)
        .map(|person| person.avatar_url.clone())
        .collect()
}

/// Downloads up to [`AVATAR_LOADS`] avatars in parallel. Individual failures
/// return `None` so the UI keeps the initials placeholder for that person.
pub async fn load_avatars(
    client: &reqwest::Client,
    urls: Vec<String>,
) -> Vec<Option<AvatarHandle>> {
    let downloads = urls.into_iter().take(AVATAR_LOADS).map(|url| {
        let client = client.clone();
        async move { fetch_avatar(&client, &url).await.ok() }
    });
    join_all(downloads).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(login: &str, kind: &str) -> Account {
        Account {
            login: login.to_string(),
            avatar_url: format!("https://avatars.githubusercontent.com/{login}?v=4"),
            html_url: format!("https://github.com/{login}"),
            kind: kind.to_string(),
        }
    }

    #[test]
    fn excludes_bots_and_non_users_while_keeping_order() {
        let accounts = vec![
            account("alice", "User"),
            account("dependabot[bot]", "Bot"),
            account("build[bot]", "User"),
            account("carol", "User"),
            account("org", "Organization"),
        ];
        let people = filter_accounts(accounts);
        let logins: Vec<&str> = people.iter().map(|person| person.login.as_str()).collect();
        assert_eq!(logins, ["alice", "carol"]);
        assert_eq!(
            people[0].avatar_url,
            "https://avatars.githubusercontent.com/alice?v=4&s=96"
        );
        assert_eq!(people[0].profile_url, "https://github.com/alice");
    }

    #[test]
    fn github_payload_keeps_the_fields_the_about_screen_needs() {
        let payload = r#"[
            {
                "login": "antwny",
                "avatar_url": "https://avatars.githubusercontent.com/u/1?v=4",
                "html_url": "https://github.com/antwny",
                "type": "User"
            },
            {
                "login": "dependabot[bot]",
                "avatar_url": "https://avatars.githubusercontent.com/in/1?v=4",
                "html_url": "https://github.com/apps/dependabot",
                "type": "Bot"
            }
        ]"#;
        let accounts: Vec<Account> = serde_json::from_str(payload).unwrap();
        let people = filter_accounts(accounts);
        assert_eq!(people.len(), 1);
        assert_eq!(people[0].login, "antwny");
        assert_eq!(people[0].profile_url, "https://github.com/antwny");
        assert_eq!(
            people[0].avatar_url,
            "https://avatars.githubusercontent.com/u/1?v=4&s=96"
        );
    }

    #[test]
    fn empty_and_bot_only_responses_leave_no_people() {
        assert!(filter_accounts(Vec::new()).is_empty());
        let bots = vec![
            account("dependabot[bot]", "Bot"),
            account("org", "Organization"),
        ];
        assert!(filter_accounts(bots).is_empty());
    }

    #[test]
    fn avatar_url_without_query_gets_a_size_parameter() {
        let account = Account {
            login: "dave".into(),
            avatar_url: "https://avatars.githubusercontent.com/dave".into(),
            html_url: "https://github.com/dave".into(),
            kind: "User".into(),
        };
        assert_eq!(
            account.into_contributor().avatar_url,
            "https://avatars.githubusercontent.com/dave?s=96"
        );
    }

    #[test]
    fn page_bounds_match_the_about_screen_layout() {
        assert_eq!(PAGE_SIZE, 100);
        assert_eq!(MAX_PAGES, 10);
        assert_eq!(TIMEOUT, Duration::from_secs(20));
        assert_eq!(AVATAR_SIZE, 96);
        assert_eq!(AVATAR_LOADS, 11);
        assert!(PAGE_CONCURRENCY >= 2 && PAGE_CONCURRENCY <= MAX_PAGES);
    }

    #[test]
    fn parses_github_link_header_next_and_last_pages() {
        let header = "<https://api.github.com/repositories/1/contributors?per_page=100&page=2>; rel=\"next\", <https://api.github.com/repositories/1/contributors?per_page=100&page=7>; rel=\"last\"";
        let links = parse_page_links(header);
        assert_eq!(
            links.next.as_deref(),
            Some("https://api.github.com/repositories/1/contributors?per_page=100&page=2")
        );
        assert_eq!(links.last_page, Some(7));
        assert_eq!(page_number_from_url("https://x/y?per_page=100&page=12"), Some(12));
        assert_eq!(page_number_from_url("https://x/y?per_page=100"), None);
        assert_eq!(parse_page_links(""), PageLinks::default());
    }

    #[test]
    fn avatar_urls_are_limited_to_visible_tiles() {
        let people: Vec<Contributor> = (0..AVATAR_LOADS + 4)
            .map(|index| Contributor {
                login: format!("user{index}"),
                avatar_url: format!("https://avatars.example/{index}"),
                profile_url: format!("https://github.com/user{index}"),
                avatar: None,
            })
            .collect();
        let urls = avatar_urls(&people);
        assert_eq!(urls.len(), AVATAR_LOADS);
        assert_eq!(urls.first().map(String::as_str), Some("https://avatars.example/0"));
        assert_eq!(urls.last().map(String::as_str), Some("https://avatars.example/10"));
    }

    #[test]
    fn contributors_url_carries_page_and_size() {
        assert_eq!(
            contributors_url(3),
            format!("{REPOSITORY_API}/contributors?per_page=100&page=3")
        );
    }
}
