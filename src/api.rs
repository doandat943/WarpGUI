use anyhow::{anyhow, Result};
use serde::Serialize;
use std::borrow::Cow;
use std::fmt;
use std::process::{Command, Output};

#[derive(Serialize, Debug, Clone)]
pub enum StatusCode {
    UnknownError,
    UnexpectedError,
    ParsingError,
    DaemonError,
    RegisterAccountError,
    Success,
}

#[derive(Serialize, Debug, Clone)]
pub struct Response {
    pub message: String,
    pub details: String,
    pub code: StatusCode,
}

impl fmt::Display for Response {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.details)
    }
}

impl From<anyhow::Error> for Response {
    fn from(err: anyhow::Error) -> Self {
        Response::new(
            StatusCode::UnknownError,
            "An error occurred",
            &format!("{:?}", err),
        )
    }
}

impl Response {
    pub fn new(code: StatusCode, message: &str, details: &str) -> Self {
        Self {
            message: message.to_string(),
            details: details.to_string(),
            code,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Api {}

impl Api {
    pub fn new() -> Self {
        Api {}
    }

    pub fn connect(&self) -> Result<bool> {
        let result = Command::new("warp-cli")
            .arg("connect")
            .output()
            .map_err(|e| anyhow!("Failed to execute warp-cli connect command: {}", e))?;
        if result.status.success() {
            let stdout = String::from_utf8_lossy(&result.stdout);
            if stdout.trim() == "Success" {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn disconnect(&self) -> Result<bool> {
        let result: Output = Command::new("warp-cli")
            .arg("disconnect")
            .output()
            .map_err(|e| anyhow!("Failed to execute warp-cli disconnect command: {}", e))?;

        if result.status.success() {
            let stdout = String::from_utf8_lossy(&result.stdout);
            let stdout: &str = stdout.trim_end_matches("\n");
            if stdout == "Success" {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn status(&self) -> Result<Response> {
        let result: Output = Command::new("warp-cli")
            .arg("status")
            .output()
            .map_err(|e| anyhow!("Failed to execute warp-cli status command: {}", e))?;

        if result.status.success() {
            let stdout: Cow<str> = String::from_utf8_lossy(&result.stdout);
            let parts: Vec<&str> = stdout.split(':').collect();

            if parts.len() > 2 {
                let lines: Vec<&str> = parts[2].split('\n').collect();
                return Ok(Response::new(StatusCode::Success, "", lines[0].trim()));
            } else if parts.len() > 1 {
                let lines: Vec<&str> = parts[1].split('\n').collect();
                return Ok(Response::new(StatusCode::Success, "", lines[0].trim()));
            }
        } else {
            let stderr: Cow<str> = String::from_utf8_lossy(&result.stderr);

            if stderr.contains("Connection refused (os error 111)") {
                return Err(anyhow!(Response::new(
                    StatusCode::DaemonError,
                    "Unable to connect to the CloudflareWARP daemon. Maybe the daemon is not running?",
                    stderr.as_ref(),
                )));
            } else {
                return Err(anyhow!(Response::new(
                    StatusCode::UnknownError,
                    "Check the logs for details",
                    stderr.as_ref(),
                )));
            }
        }

        Err(anyhow!(Response::new(
            StatusCode::ParsingError,
            "Unexpected error while parsing warp-cli output",
            "No details available",
        )
        .to_string()))
    }

    pub fn is_connected(&self) -> Result<bool> {
        let status = self.status()?;
        Ok(status.details == "Connecting" || status.details == "Connected")
    }

    pub fn register_account(&self) -> Result<Response> {
        let result: Output = Command::new("warp-cli")
            .arg("registration")
            .arg("new")
            .output()
            .map_err(|e| anyhow!("Failed to execute warp-cli registration new: {}", e))?;

        if result.status.success() {
            let result: Cow<str> = String::from_utf8_lossy(&result.stdout);
            let parts: Vec<&str> = result.split("\n").collect();

            if parts[0] == "Success" {
                Ok(Response::new(
                    StatusCode::Success,
                    "Register account",
                    "Successful account registration",
                ))
            } else {
                Err(anyhow!(Response::new(
                    StatusCode::RegisterAccountError,
                    "Register account failed",
                    result.to_string().as_ref(),
                )))
            }
        } else {
            let error: Cow<str> = String::from_utf8_lossy(&result.stderr);
            Err(anyhow!(Response::new(
                StatusCode::UnknownError,
                "Error",
                error.to_string().as_ref()
            )))
        }
    }

    pub fn delete_account(&self) -> Result<Response> {
        let result: Output = Command::new("warp-cli")
            .arg("registration")
            .arg("delete")
            .output()
            .map_err(|e| anyhow!("Failed to execute warp-cli registration delete: {}", e))?;

        if result.status.success() {
            let result: Cow<str> = String::from_utf8_lossy(&result.stdout);
            let parts: Vec<&str> = result.split("\n").collect();

            if parts[0] == "Success" {
                Ok(Response::new(
                    StatusCode::Success,
                    "Account deletion",
                    "Successful account deletion",
                ))
            } else {
                Err(anyhow!(Response::new(
                    StatusCode::RegisterAccountError,
                    "Deletion account failed",
                    result.to_string().as_ref(),
                )))
            }
        } else {
            let error: Cow<str> = String::from_utf8_lossy(&result.stderr);
            Err(anyhow!(Response::new(
                StatusCode::UnknownError,
                "Error",
                error.to_string().as_ref()
            )))
        }
    }
}