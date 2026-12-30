use std::time::{Duration, SystemTime};

use crate::{
    enums::{AvailabilityStatus as Status, Confidence, DetectionMethod as Method, Platform},
    value_objects::{ProfileUrl, Username},
};

/// Facts common to every outcome of one check.
#[derive(Debug, Clone)]
pub struct CheckContext {
    pub username: Username,
    pub platform: Platform,
    pub checked_at: SystemTime,
    pub duration: Duration,
}

/// Fields are private so that only valid combinations can be built.
#[derive(Debug, Clone)]
pub struct AvailabilityResult {
    context: CheckContext,
    status: Status,
    confidence: Confidence,
    method: Method,
    profile_url: Option<ProfileUrl>,
    detail: Option<String>,
}

impl AvailabilityResult {
    fn build(
        context: CheckContext,
        status: Status,
        confidence: Confidence,
        method: Method,
    ) -> Self {
        Self {
            context,
            status,
            confidence,
            method,
            profile_url: None,
            detail: None,
        }
    }

    pub fn taken(context: CheckContext, url: ProfileUrl) -> Self {
        let mut r = Self::build(
            context,
            Status::Taken,
            Confidence::Confirmed,
            Method::OfficialApi,
        );
        r.profile_url = Some(url);
        r
    }

    /// There is deliberately no constructor for a "confirmed" available name.
    pub fn likely_available(context: CheckContext) -> Self {
        Self::build(
            context,
            Status::Available,
            Confidence::Probable,
            Method::OfficialApi,
        )
    }

    /// `url` lets the user verify by hand.
    pub fn unknown(
        context: CheckContext,
        method: Method,
        reason: impl Into<String>,
        url: Option<ProfileUrl>,
    ) -> Self {
        let mut r = Self::build(context, Status::Unknown, Confidence::None, method);
        r.profile_url = url;
        r.detail = Some(reason.into());
        r
    }

    pub fn invalid(context: CheckContext, reason: impl Into<String>) -> Self {
        let mut r = Self::build(
            context,
            Status::Invalid,
            Confidence::Confirmed,
            Method::LocalRule,
        );
        r.detail = Some(reason.into());
        r
    }

    pub fn error(context: CheckContext, description: impl Into<String>) -> Self {
        let mut r = Self::build(
            context,
            Status::Error,
            Confidence::None,
            Method::OfficialApi,
        );
        r.detail = Some(description.into());
        r
    }

    /// Rebuilds a stored result, refusing combinations no constructor allows.
    pub fn restore(
        context: CheckContext,
        status: Status,
        confidence: Confidence,
        method: Method,
        profile_url: Option<ProfileUrl>,
        detail: Option<String>,
    ) -> Option<Self> {
        let expected = match status {
            Status::Available => Confidence::Probable,
            Status::Taken | Status::Invalid => Confidence::Confirmed,
            Status::Unknown | Status::Error => Confidence::None,
        };
        let mut result = Self::build(context, status, confidence, method);
        result.profile_url = profile_url;
        result.detail = detail;
        (confidence == expected).then_some(result)
    }

    pub fn context(&self) -> &CheckContext {
        &self.context
    }
    pub fn status(&self) -> Status {
        self.status
    }
    pub fn confidence(&self) -> Confidence {
        self.confidence
    }
    pub fn method(&self) -> Method {
        self.method
    }
    pub fn profile_url(&self) -> Option<&ProfileUrl> {
        self.profile_url.as_ref()
    }
    /// Reason for an unknown, invalid or error outcome.
    pub fn detail(&self) -> Option<&str> {
        self.detail.as_deref()
    }
}
