//! Messages for the person using the app.

/// Something to tell the person, with the web status code that goes with it.
#[derive(Debug)]
pub struct Problem {
    pub status: u16,
    pub message: String,
}

impl Problem {
    pub fn new(status: u16, message: impl Into<String>) -> Self {
        Self { status, message: message.into() }
    }
}

impl std::error::Error for Problem {}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<anyhow::Error> for Problem {
    /// Keeps the status of a problem that travelled as an ordinary error.
    fn from(e: anyhow::Error) -> Self {
        e.downcast().unwrap_or_else(|e| Self::new(502, format!("{e:#}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_survives_the_trip_through_anyhow() {
        let e: anyhow::Error = Problem::new(404, "not there").into();
        assert_eq!(Problem::from(e).status, 404);
        let p = Problem::from(anyhow::anyhow!("broken").context("reading"));
        assert_eq!((p.status, p.message.as_str()), (502, "reading: broken"));
    }
}
