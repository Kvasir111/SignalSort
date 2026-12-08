use crate::core::{Episode, Kind, Match};
use anyhow::{Context, Result, bail, ensure};
use reqwest::blocking::Client;
use serde_json::Value;
use std::{collections::HashMap, thread, time::Duration};

pub struct Providers {
    client: Client,
    cache: HashMap<String, Value>,
}
impl Providers {
    pub fn new() -> Result<Self> {
        Ok(Self {
            client: Client::builder()
                .timeout(Duration::from_secs(20))
                .user_agent("SignalSort/1.0 (local desktop media organizer)")
                .build()?,
            cache: HashMap::new(),
        })
    }
    fn get(&mut self, url: &str, parameters: &[(&str, &str)], token: &str) -> Result<Value> {
        let mut key = reqwest::Url::parse(url)?;
        key.query_pairs_mut()
            .extend_pairs(parameters.iter().copied());
        let key = format!("{key}|{token}"); // In-memory only; never logged/persisted.
        if let Some(data) = self.cache.get(&key) {
            return Ok(data.clone());
        }
        for attempt in 0..3 {
            let mut request = self
                .client
                .get(url)
                .query(parameters)
                .header("Accept", "application/json");
            if !token.is_empty() {
                request = request.bearer_auth(token);
            }
            let response = request
                .send()
                .context("Could not reach the online source. Check your connection and retry")?;
            let status = response.status().as_u16();
            if (status == 429 || status == 503) && attempt < 2 {
                let delay = response
                    .headers()
                    .get("Retry-After")
                    .and_then(|s| s.to_str().ok())
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(2)
                    .min(10);
                thread::sleep(Duration::from_secs(delay));
                continue;
            }
            if [401, 403].contains(&status) && !token.is_empty() {
                bail!("TMDB rejected the token. Add an API Read Access Token in Settings");
            }
            ensure!(
                (200..300).contains(&status),
                "Online source returned HTTP {status}. Retry or check the selected episode numbers"
            );
            let data: Value = response
                .json()
                .context("The online source returned invalid data")?;
            self.cache.insert(key, data.clone());
            return Ok(data);
        }
        bail!("Online source is busy; retry later")
    }
    pub fn search(
        &mut self,
        kind: Kind,
        query: &str,
        token: &str,
        year: &str,
    ) -> Result<Vec<Match>> {
        ensure!(!query.trim().is_empty(), "Enter a movie or TV title");
        match kind {
            Kind::Movie => {
                ensure!(
                    !token.trim().is_empty(),
                    "Movie matching needs a TMDB read-access token. Add it in Settings"
                );
                ensure!(
                    year.is_empty()
                        || (year.len() == 4 && year.chars().all(|c| c.is_ascii_digit())),
                    "Movie year must have four digits or be empty"
                );
                let mut parameters = vec![("query", query), ("include_adult", "false")];
                if !year.is_empty() {
                    parameters.push(("year", year));
                }
                let data = self.get(
                    "https://api.themoviedb.org/3/search/movie",
                    &parameters,
                    token.trim(),
                )?;
                parse_movies(&data)
            }
            Kind::Tv => parse_shows(&self.get(
                "https://api.tvmaze.com/search/shows",
                &[("q", query)],
                "",
            )?),
        }
    }
    pub fn guide(&mut self, matched: &Match) -> Result<Vec<Episode>> {
        let id = matched.id.context("Choose a TV show first")?;
        let data = self.get(
            &format!("https://api.tvmaze.com/shows/{id}/episodes"),
            &[("specials", "1")],
            "",
        )?;
        serde_json::from_value(data).context("Episode guide returned invalid data")
    }
    pub fn episode(&mut self, matched: &Match, season: u32, episode: u32) -> Result<Episode> {
        let id = matched.id.context("Choose a TV show first")?;
        let data = self.get(
            &format!("https://api.tvmaze.com/shows/{id}/episodebynumber"),
            &[
                ("season", &season.to_string()),
                ("number", &episode.to_string()),
            ],
            "",
        )?;
        serde_json::from_value(data).context("Episode lookup returned invalid data")
    }
}
fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_owned()
}
fn array<'a>(data: &'a Value, key: &str) -> Result<&'a Vec<Value>> {
    data[key]
        .as_array()
        .context("Source returned an unexpected response")
}
fn year(date: &str) -> String {
    date.chars().take(4).collect()
}
pub fn parse_movies(data: &Value) -> Result<Vec<Match>> {
    Ok(array(data, "results")?
        .iter()
        .take(20)
        .map(|m| {
            let title = text(m, "title");
            let year = year(&text(m, "release_date"));
            Match {
                label: format!(
                    "{title} ({})",
                    if year.is_empty() {
                        "unknown year"
                    } else {
                        &year
                    }
                ),
                title,
                year,
                description: text(m, "overview"),
                id: m["id"].as_u64(),
                source: format!("https://www.themoviedb.org/movie/{}", m["id"]),
            }
        })
        .collect())
}
pub fn parse_shows(data: &Value) -> Result<Vec<Match>> {
    let tags = regex::Regex::new("<[^>]+>")?;
    Ok(data
        .as_array()
        .context("Source returned an unexpected response")?
        .iter()
        .take(20)
        .map(|m| {
            let m = &m["show"];
            let title = text(m, "name");
            let year = year(&text(m, "premiered"));
            let network = m["network"]["name"]
                .as_str()
                .or_else(|| m["webChannel"]["name"].as_str())
                .unwrap_or_default();
            Match {
                label: format!("{title} ({year}) · {} · {network}", text(m, "language")),
                title,
                year,
                id: m["id"].as_u64(),
                source: text(m, "url"),
                description: tags.replace_all(&text(m, "summary"), "").into_owned(),
            }
        })
        .collect())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maps_all_source_types() {
        let movies = parse_movies(&serde_json::json!({"results":[{"id":1,"title":"Arrival","release_date":"2016-11-11"}]})).unwrap();
        assert_eq!(movies[0].year, "2016");
        let shows = parse_shows(&serde_json::json!([{"show":{"id":1,"name":"Show","premiered":"2022-01-01","summary":"<p>Plot</p>"}}])).unwrap();
        assert_eq!(shows[0].description, "Plot");
    }
    #[test]
    fn movie_token_and_year_validated_before_network() {
        let mut p = Providers::new().unwrap();
        assert!(p.search(Kind::Movie, "Arrival", "", "").is_err());
        assert!(
            p.search(Kind::Movie, "Arrival", "example", "twenty")
                .is_err()
        );
    }
}
