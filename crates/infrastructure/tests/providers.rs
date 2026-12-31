// Test helpers may panic on setup failure.
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use handlescout_domain::{
    enums::AvailabilityStatus::{self, Available, Invalid, Taken, Unknown},
    errors::ProviderError,
    providers::PlatformProvider,
    value_objects::Username,
};
use handlescout_infrastructure::{
    http::{HttpClient, Secret},
    providers::*,
};
use serde_json::{Value, json};
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

async fn server(reply: ResponseTemplate) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(reply)
        .mount(&server)
        .await;
    server
}

fn ok(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

fn http() -> HttpClient {
    HttpClient::new(Duration::from_secs(5)).unwrap()
}

fn token() -> Option<Secret> {
    Some(Secret::new("test-token"))
}

async fn status(
    provider: &dyn PlatformProvider,
    name: &str,
) -> Result<AvailabilityStatus, ProviderError> {
    let name = Username::parse(name).unwrap();
    provider.check_username(&name).await.map(|r| r.status())
}

#[tokio::test]
async fn github_outcomes() {
    for (reply, expected) in [
        (ok(json!({"login": "DevSabt"})), Ok(Taken)),
        (ResponseTemplate::new(404), Ok(Available)),
        (ok(json!({})), Ok(Unknown)),
        (ResponseTemplate::new(401), Err(ProviderError::Unauthorized)),
        (ResponseTemplate::new(403), Err(ProviderError::Forbidden)),
        (ResponseTemplate::new(503), Err(ProviderError::Server(503))),
        (
            ResponseTemplate::new(429).insert_header("retry-after", "7"),
            Err(ProviderError::RateLimited {
                retry_after: Some(Duration::from_secs(7)),
            }),
        ),
        (
            ResponseTemplate::new(302).insert_header("location", "https://example.com"),
            Err(ProviderError::UnexpectedResponse("HTTP 302".into())),
        ),
    ] {
        let server = server(reply).await;
        let provider = GitHubProvider::new(http(), server.uri(), None);
        assert_eq!(status(&provider, "devsabt").await, expected);
    }
}

#[tokio::test]
async fn x_only_trusts_an_explicit_not_found() {
    let missing = json!({"errors": [{"type": "https://api.x.com/2/problems/resource-not-found"}]});
    let suspended = json!({"errors": [{"detail": "User has been suspended"}]});
    for (reply, expected) in [
        (ok(json!({"data": {"username": "devsabt"}})), Taken),
        (ok(missing), Available),
        (ok(suspended), Unknown),
        (ResponseTemplate::new(404), Unknown),
    ] {
        let server = server(reply).await;
        let provider = XProvider::new(http(), server.uri(), token());
        assert_eq!(status(&provider, "devsabt").await, Ok(expected));
    }
}

#[tokio::test]
async fn youtube_outcomes() {
    for (reply, expected) in [
        (ok(json!({"items": [{"id": "UC1"}]})), Taken),
        (ok(json!({"pageInfo": {"totalResults": 0}})), Available),
        (ok(json!({})), Unknown),
    ] {
        let server = server(reply).await;
        let provider = YouTubeProvider::new(http(), server.uri(), token());
        assert_eq!(status(&provider, "devsabt").await, Ok(expected));
    }
}

#[tokio::test]
async fn instagram_never_reports_available() {
    for (reply, expected) in [
        (
            ok(json!({"business_discovery": {"username": "devsabt"}})),
            Taken,
        ),
        (ok(json!({})), Unknown),
        (ResponseTemplate::new(400), Unknown),
    ] {
        let server = server(reply).await;
        let credentials = InstagramCredentials {
            account_id: 1,
            token: Secret::new("t"),
        };
        let provider = InstagramProvider::new(http(), server.uri(), Some(credentials));
        assert_eq!(status(&provider, "devsabt").await, Ok(expected));
    }
}

#[tokio::test]
async fn offline_cases_send_nothing() {
    let server = server(ResponseTemplate::new(500)).await;
    let x = XProvider::new(http(), server.uri(), None);
    let github = GitHubProvider::new(http(), server.uri(), None);
    assert_eq!(status(&x, "devsabt").await, Ok(Unknown));
    assert_eq!(status(&LinkedInProvider, "devsabt").await, Ok(Unknown));
    assert_eq!(status(&github, "devsabt_official").await, Ok(Invalid));
    assert_eq!(status(&x, "devsabt_official").await, Ok(Invalid));
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn oversized_and_unreachable_replies_are_errors() {
    let server =
        server(ResponseTemplate::new(200).set_body_bytes(vec![b'a'; 2 * 1024 * 1024])).await;
    let provider = GitHubProvider::new(http(), server.uri(), None);
    assert_eq!(
        status(&provider, "devsabt").await,
        Err(ProviderError::UnexpectedResponse("body too large".into()))
    );
    // Nothing listens on port 1.
    let provider = GitHubProvider::new(http(), "http://127.0.0.1:1", None);
    assert!(matches!(
        status(&provider, "devsabt").await,
        Err(ProviderError::Network(_))
    ));
}
