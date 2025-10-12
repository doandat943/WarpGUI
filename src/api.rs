use anyhow::{anyhow, Result};
use serde::Serialize;
use std::borrow::Cow;
use std::fmt;
use std::process::{Command, Output};

#[derive(Serialize, Debug, Clone)]
pub enum StatusCode {
    UnknownError,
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
            
            // Parse "Status update: <status>" format
            let raw_status = stdout
                .lines()
                .find(|line| line.starts_with("Status update:"))
                .and_then(|line| line.split(':').nth(1))
                .map(|s| s.trim())
                .unwrap_or("Unknown");

            // Parse and format detailed status messages
            let formatted_status = Self::format_status_message(raw_status);

            return Ok(Response::new(StatusCode::Success, "", &formatted_status));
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
    }

    fn format_status_message(raw_status: &str) -> String {
        let lower_status = raw_status.to_lowercase();
        
        // Check for final states first
        if lower_status == "connected" {
            return "Connected".to_string();
        }
        
        if lower_status == "disconnected" {
            return "Disconnected".to_string();
        }
        
        // Everything else is considered "Connecting"
        // This includes: "Connecting", "Performing connectivity check", 
        // "Establishing connection", "Happy Eyeballs", "Validating DNS", etc.
        "Connecting".to_string()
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