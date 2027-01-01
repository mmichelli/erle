//! The laptop app speaking to Erle's service on the same machine, for the two things that need
//! it: the editor, and turning a recording into words. How the service is asked is in
//! `erle-desk`, which every program here asks it with. This is what the app reads out of the answers.
pub use erle_desk::service::{answered, follows, have, recorder, service, set, setting, settings, Said, Service};
use serde_json::Value;

/// One suggestion of the editor's, as the service sends it.
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    pub block: u32,
    pub start: usize,
    pub end: usize,
    pub sort: String,
    pub why: String,
    pub offers: Vec<String>,
}

pub fn suggestions(answer: &Value) -> Vec<Suggestion> {
    said(answer, |v| suggestion(v, u32::try_from(v["block"].as_u64()?).ok()?))
}

/// The answers to what the writer asked, about the page they were asked about, and where the
/// words would go to if it is that.
pub fn answers(answer: &Value) -> Vec<(Suggestion, Option<usize>)> {
    said(answer, |v| Some((suggestion(v, 0)?, v["to"].as_u64().and_then(|to| usize::try_from(to).ok()))))
}

fn said<T>(answer: &Value, one: impl Fn(&Value) -> Option<T>) -> Vec<T> {
    answer["suggestions"].as_array().map(|all| all.iter().filter_map(one).collect()).unwrap_or_default()
}

fn suggestion(v: &Value, block: u32) -> Option<Suggestion> {
        Some(Suggestion {
            block,
            start: usize::try_from(v["start"].as_u64()?).ok()?,
            end: usize::try_from(v["end"].as_u64()?).ok()?,
            sort: v["sort"].as_str()?.to_string(),
            why: v["why"].as_str().unwrap_or("").to_string(),
            offers: v["offers"].as_array().map(|o| o.iter().filter_map(|s| s.as_str().map(String::from)).collect()).unwrap_or_default(),
        })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    pub use erle_desk::service::stand_in::fake;

    #[test]
    fn it_asks_with_the_key_and_reads_what_the_editor_suggests() {
        let (service, seen) = fake(200, r#"{"name":"Pricing","suggestions":[{"block":3,"sort":"query","start":18,"end":26,"why":"Which day?","offers":["Friday"]},{"sort":"broken"}]}"#);
        let answer = service.ask("/doc/edit", &serde_json::json!({"name": "Pricing"})).unwrap();
        assert_eq!(suggestions(&answer), [Suggestion { block: 3, start: 18, end: 26, sort: "query".into(), why: "Which day?".into(), offers: vec!["Friday".into()] }]);
        let asked = seen.join().unwrap();
        assert!(asked.starts_with("POST /doc/edit HTTP/1.1"), "{asked}");
        assert!(asked.to_lowercase().contains("x-erle-key: right") && asked.ends_with(r#"{"name":"Pricing"}"#), "{asked}");
    }
}
