/*!
 * Error handling for YouTube Downloader and Encoder
 * 
 * Last Change Made: Comprehensive error types covering all expected failure modes
 * including network issues, FFmpeg problems, and file system errors.
 */

use thiserror::Error;

/// Main error type for the YouTube downloader and encoder application
/// 
/// Expected to be used by: All modules for consistent error handling
/// Last Change Made: Complete error enum with detailed variants for all failure scenarios
#[derive(Error, Debug)]
pub enum YtDlerError {
    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON parsing error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("URL parsing error: {0}")]
    Url(#[from] url::ParseError),

    #[error("Invalid YouTube URL: {url}")]
    InvalidYouTubeUrl { url: String },

    #[error("Video not found or unavailable: {url}")]
    VideoNotFound { url: String },

    #[error("Download failed: {reason}")]
    DownloadFailed { reason: String },

    #[error("Encoding failed: {reason}")]
    EncodingFailed { reason: String },

    #[error("FFmpeg not found or not executable")]
    FfmpegNotFound,

    #[error("yt-dlp not found or not executable")]
    YtDlpNotFound,

    #[error("Invalid video quality: {quality}")]
    InvalidVideoQuality { quality: String },

    #[error("Invalid encoding profile: {profile}")]
    InvalidEncodingProfile { profile: String },

    #[error("File not found: {path}")]
    FileNotFound { path: String },

    #[error("Permission denied: {path}")]
    PermissionDenied { path: String },

    #[error("Disk full or insufficient space")]
    DiskFull,

    #[error("Configuration error: {message}")]
    Config { message: String },

    #[error("Process execution failed: {command} - {error}")]
    ProcessFailed { command: String, error: String },

    #[error("Operation cancelled by user")]
    Cancelled,

    #[error("Timeout occurred during {operation}")]
    Timeout { operation: String },

    #[error("Unsupported format: {format}")]
    UnsupportedFormat { format: String },

    #[error("Internal error: {message}")]
    Internal { message: String },
}

/// Result type alias for convenience
/// 
/// Expected to be used by: All public APIs throughout the application
/// Last Change Made: Standard Result alias for consistent return types
pub type Result<T> = std::result::Result<T, YtDlerError>;

impl YtDlerError {
    /// Check if the error is recoverable (user can retry)
    /// 
    /// Expected to be called by: GUI error handling, CLI retry logic
    /// Last Change Made: Method to categorize errors for user experience improvements
    pub fn is_recoverable(&self) -> bool {
        match self {
            YtDlerError::Network(_) => true,
            YtDlerError::Timeout { .. } => true,
            YtDlerError::VideoNotFound { .. } => false,
            YtDlerError::FfmpegNotFound => false,
            YtDlerError::YtDlpNotFound => false,
            YtDlerError::InvalidYouTubeUrl { .. } => false,
            YtDlerError::InvalidVideoQuality { .. } => false,
            YtDlerError::InvalidEncodingProfile { .. } => false,
            YtDlerError::PermissionDenied { .. } => false,
            YtDlerError::DiskFull => false,
            YtDlerError::UnsupportedFormat { .. } => false,
            YtDlerError::Cancelled => false,
            _ => true,
        }
    }

    /// Get user-friendly error message
    /// 
    /// Expected to be called by: GUI error display, CLI error formatting
    /// Last Change Made: Method to provide user-facing error descriptions
    pub fn user_message(&self) -> String {
        match self {
            YtDlerError::Network(_) => {
                "Network connection failed. Please check your internet connection and try again.".to_string()
            }
            YtDlerError::VideoNotFound { .. } => {
                "Video not found or is private/unavailable. Please check the URL.".to_string()
            }
            YtDlerError::InvalidYouTubeUrl { .. } => {
                "Invalid YouTube URL. Please provide a valid YouTube video URL.".to_string()
            }
            YtDlerError::FfmpegNotFound => {
                "FFmpeg is required but not found. Please install FFmpeg and ensure it's in your PATH.".to_string()
            }
            YtDlerError::YtDlpNotFound => {
                "yt-dlp is required but not found. Please install yt-dlp and ensure it's in your PATH.".to_string()
            }
            YtDlerError::DiskFull => {
                "Insufficient disk space. Please free up space and try again.".to_string()
            }
            YtDlerError::PermissionDenied { .. } => {
                "Permission denied. Please check file/directory permissions.".to_string()
            }
            YtDlerError::Cancelled => {
                "Operation was cancelled.".to_string()
            }
            _ => self.to_string(),
        }
    }

    /// Get suggested action for the error
    /// 
    /// Expected to be called by: GUI help text, CLI usage suggestions
    /// Last Change Made: Method to provide actionable suggestions to users
    pub fn suggested_action(&self) -> Option<String> {
        match self {
            YtDlerError::FfmpegNotFound => {
                Some("Install FFmpeg: https://ffmpeg.org/download.html".to_string())
            }
            YtDlerError::YtDlpNotFound => {
                Some("Install yt-dlp: pip install yt-dlp".to_string())
            }
            YtDlerError::Network(_) => {
                Some("Check your internet connection and try again".to_string())
            }
            YtDlerError::InvalidYouTubeUrl { .. } => {
                Some("Use a valid YouTube URL format: https://www.youtube.com/watch?v=...".to_string())
            }
            YtDlerError::DiskFull => {
                Some("Free up disk space or choose a different output location".to_string())
            }
            _ => None,
        }
    }
}

// finished code
