use std::time::Duration;

use cosmic::iced::widget::image::Handle as ImageHandle;
use futures::future::join_all;
use serde::Deserialize;

pub const REPOSITORY_API: &str = "https://api.github.com/repos/antwny/aura";
pub const CONTRIBUTORS_GRAPH_URL: &str = "https://github.com/antwny/aura/graphs/contributors";
/// How many people GitHub hands back in one page of contributors.
const PAGE_SIZE: usize = 100;
/// How many pages of contributors a load reads at most.
const MAX_PAGES: usize = 10;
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

async fn get_json<T: serde::de::DeserializeOwned>(
    client: &reqwest::Client,
    url: &str,
) -> Result<T, String> {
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

    response
        .json::<T>()
        .await
        .map_err(|error| format!("No se pudo leer la respuesta de GitHub: {error}"))
}

async fn fetch_contributors(client: &reqwest::Client) -> Result<Vec<Contributor>, String> {
    let mut people = Vec::new();
    for page in 1..=MAX_PAGES {
        let url = format!("{REPOSITORY_API}/contributors?per_page={PAGE_SIZE}&page={page}");
        let accounts: Vec<Account> = get_json(client, &url).await?;
        let count = accounts.len();
        people.extend(filter_accounts(accounts));
        if count < PAGE_SIZE {
            break;
        }
    }
    Ok(people)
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

/// Loads every contributor in GitHub contribution order, then downloads the
/// avatars shown by the About screen. Avatar failures fall back to initials.
pub async fn load(client: &reqwest::Client) -> Result<Vec<Contributor>, String> {
    let mut people = fetch_contributors(client).await?;
    let requests: Vec<(usize, String)> = people
        .iter()
        .take(AVATAR_LOADS)
        .enumerate()
        .map(|(index, person)| (index, person.avatar_url.clone()))
        .collect();
    let downloads = requests.into_iter().map(|(index, url)| {
        let client = client.clone();
        async move { (index, fetch_avatar(&client, &url).await) }
    });
    for (index, result) in join_all(downloads).await {
        if let Ok(avatar) = result {
            if let Some(person) = people.get_mut(index) {
                person.avatar = Some(avatar);
            }
        }
    }
    Ok(people)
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
    }
}
