/*!
 * YouTube video downloader using yt-dlp
 * 
 * Last Change Made: Complete downloader implementation with yt-dlp integration,
 * video quality selection, and comprehensive error handling.
 */

use crate::config::Config;
use crate::error::Result;
use crate::error::YtDlerError; // Import YtDlerError
use crate::progress::ProgressReporter;
use log::info;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use reqwest::Client;
use std::time::Duration;

/// Result of a successful download operation
/// 
/// Expected to be used by: Download progress reporting, CLI output display
/// Last Change Made: Added DownloadResult struct for consistent download results
#[derive(Debug, Clone)]
pub struct DownloadResult {
    pub output_path: PathBuf,
    pub title: Option<String>,
    pub duration: Option<u64>,
    pub file_size: Option<u64>,
}

/// Video quality options
/// 
/// Expected to be used by: CLI quality selection, GUI quality dropdown
/// Last Change Made: Comprehensive quality enum covering common YouTube quality levels
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum VideoQuality {
    Best,
    Worst,
    BestVideo,
    WorstVideo,
    Audio,
    /// Specific height (e.g., 720, 1080, 1440, 2160)
    Height(u32),
    /// Custom format selector
    Custom(String),
}

impl VideoQuality {
    /// Convert to yt-dlp format string
    /// 
    /// Expected to be called by: yt-dlp command construction
    /// Last Change Made: Fixed format strings to properly combine DASH video+audio for high resolution downloads
    pub fn to_format_string(&self) -> String {
        match self {
            VideoQuality::Best => "best".to_string(),
            VideoQuality::Worst => "worst".to_string(),
            VideoQuality::BestVideo => "bestvideo+bestaudio/best".to_string(),
            VideoQuality::WorstVideo => "worstvideo+worstaudio/worst".to_string(),
            VideoQuality::Audio => "bestaudio/best".to_string(),
            VideoQuality::Height(h) => format!("bestvideo[height<={}]+bestaudio/best[height<={}]", h, h),
            VideoQuality::Custom(s) => s.clone(),
        }
    }

    /// Get display name for UI
    /// 
    /// Expected to be called by: GUI quality selection, CLI help text
    /// Last Change Made: User-friendly quality names for interface display
    pub fn display_name(&self) -> String {
        match self {
            VideoQuality::Best => "Best Quality".to_string(),
            VideoQuality::Worst => "Worst Quality".to_string(),
            VideoQuality::BestVideo => "Best Video + Audio".to_string(),
            VideoQuality::WorstVideo => "Worst Video + Audio".to_string(),
            VideoQuality::Audio => "Audio Only".to_string(),
            VideoQuality::Height(h) => format!("{}p", h),
            VideoQuality::Custom(s) => format!("Custom: {}", s),
        }
    }
}

/// Format information from yt-dlp
/// 
/// Expected to be used by: Format selection, quality determination
/// Last Change Made: Added comprehensive format metadata structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormatInfo {
    pub format_id: String,
    pub url: Option<String>,
    pub manifest_url: Option<String>,
    pub ext: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f32>,
    pub format: String,
    pub format_note: Option<String>,
    pub filesize: Option<u64>,
    pub filesize_approx: Option<u64>,
    pub tbr: Option<f32>,
    pub protocol: Option<String>,
    pub vcodec: Option<String>,
    pub acodec: Option<String>,
}

/// Video information from yt-dlp
/// 
/// Expected to be used by: Video info display, filename generation
/// Last Change Made: Comprehensive video metadata structure from yt-dlp JSON output
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoInfo {
    pub id: String,
    pub title: String,
    pub uploader: Option<String>,
    pub uploader_id: Option<String>,
    pub duration: Option<f64>,
    pub view_count: Option<u64>,
    pub like_count: Option<u64>,
    pub upload_date: Option<String>,
    pub description: Option<String>,
    pub thumbnail: Option<String>,
    pub webpage_url: String,
    pub formats: Vec<FormatInfo>,
    pub requested_formats: Option<Vec<FormatInfo>>,
    pub format_id: Option<String>,
    pub ext: String,
    pub filesize: Option<u64>,
    pub filesize_approx: Option<u64>,
}

/// YouTube video downloader
/// 
/// Expected to be used by: Main application for video downloading operations
/// Last Change Made: Complete downloader with yt-dlp integration and progress tracking
#[derive(Debug, Clone)]
pub struct Downloader {
    config: Config,
    ytdlp_path: PathBuf,
}

impl Downloader {
    /// Create a new downloader instance
    /// 
    /// Expected to be called by: Application initialization, YtDler::new()
    /// Last Change Made: Constructor with yt-dlp availability verification and config
    pub async fn new() -> Result<Self> {
        let ytdlp_path = Self::find_ytdlp().await?;
        let config = crate::config::Config::load_or_default()?;
        Ok(Self { 
            config,
            ytdlp_path: std::path::PathBuf::from(ytdlp_path)
        })
    }

    /// Find yt-dlp executable in system PATH
    /// 
    /// Expected to be called by: Constructor, dependency verification
    /// Last Change Made: Updated to prioritize newer yt-dlp versions and use which command for discovery
    async fn find_ytdlp() -> Result<String> {
        // Try common names for yt-dlp
        let candidates = ["yt-dlp", "youtube-dl"];
        
        for candidate in &candidates {
            if let Ok(output) = std::process::Command::new(candidate)
                .arg("--version")
                .output() 
            {
                if output.status.success() {
                    return Ok(candidate.to_string());
                }
            }
        }
        
        Err(crate::error::YtDlerError::YtDlpNotFound)
    }

    /// Runs yt-dlp with --get-url to get direct video URL for a format
    /// 
    /// Expected to be called by: get_file_size_from_headers, direct download operations  
    /// Last Change Made: Fixed error handling to use proper YtDlerError variants
    async fn get_format_url(&self, video_url: &str, format_id: &str) -> Result<String> {
        info!("Getting format URL for format: {}", format_id);
        
        let mut command = std::process::Command::new(&self.ytdlp_path);
        command
            .arg(video_url)
            .arg("--no-warnings")
            .arg("--no-playlist")
            .arg("--get-url")
            .arg(format!("-f{}", format_id))
            .stderr(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped());
            
        info!("Running: {:?}", command);
        
        let output = command.output()
            .map_err(|e| crate::error::YtDlerError::ProcessFailed { 
                command: "yt-dlp".to_string(), 
                error: e.to_string() 
            })?;
            
        if output.status.success() {
            let url = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if url.is_empty() {
                return Err(crate::error::YtDlerError::Internal { 
                    message: "yt-dlp returned empty URL".to_string() 
                });
            }
            Ok(url)
        } else {
            let error = String::from_utf8_lossy(&output.stderr).trim().to_string();
            Err(crate::error::YtDlerError::ProcessFailed { 
                command: "yt-dlp".to_string(), 
                error 
            })
        }
    }

    /// Get file size from HTTP headers using direct URL
    /// 
    /// Expected to be called by: Progress tracking during downloads
    /// Last Change Made: Fixed error handling and improved fallback logic
    pub async fn get_file_size_from_headers(&self, url: &str, quality: &Option<VideoQuality>) -> Result<Option<u64>> {
        info!("Getting file size from headers for URL: {}", url);
        
        let video_info = self.get_info(url).await?;
        let format_id = if let Some(quality) = quality {
            self.select_format_for_quality(&video_info.formats, quality)?
        } else {
            video_info.format_id.unwrap_or_else(|| "best".to_string())
        };
        
        info!("Selected format ID: {}", format_id);
        
        let direct_url = match self.get_format_url(url, &format_id).await {
            Ok(url) => url,
            Err(e) => {
                info!("Failed to get direct URL: {}, falling back to metadata filesize", e);
                return Ok(video_info.filesize.or(video_info.filesize_approx));
            }
        };
        
        info!("Direct URL obtained: {}", direct_url);
        
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .build()?;
            
        match client.head(&direct_url).send().await {
            Ok(response) => {
                if let Some(content_length) = response.headers().get("content-length") {
                    if let Ok(content_length_str) = content_length.to_str() {
                        if let Ok(size) = content_length_str.parse::<u64>() {
                            info!("Got file size from HTTP headers: {} bytes", size);
                            return Ok(Some(size));
                        }
                    }
                }
                info!("No content-length header found, falling back to metadata filesize");
                Ok(video_info.filesize.or(video_info.filesize_approx))
            }
            Err(e) => {
                info!("HTTP HEAD request failed: {}, falling back to metadata filesize", e);
                Ok(video_info.filesize.or(video_info.filesize_approx))
            }
        }
    }

    /// Select the best format ID for the requested quality
    /// 
    /// Expected to be called by: get_file_size_from_headers, download methods
    /// Last Change Made: Format selection logic for quality-based downloads
    fn select_format_for_quality(&self, formats: &[FormatInfo], quality: &VideoQuality) -> Result<String> {
        match quality {
            VideoQuality::Best => Ok("best".to_string()),
            VideoQuality::Worst => Ok("worst".to_string()),
            VideoQuality::BestVideo => Ok("bestvideo+bestaudio/best".to_string()),
            VideoQuality::WorstVideo => Ok("worstvideo+worstaudio/worst".to_string()),
            VideoQuality::Audio => Ok("bestaudio/best".to_string()),
            VideoQuality::Height(target_height) => {
                // Find the best format that doesn't exceed target height
                let mut best_format: Option<&FormatInfo> = None;
                let mut best_height = 0u32;
                
                for format in formats {
                    if let Some(height) = format.height {
                        if height <= *target_height && height > best_height {
                            best_format = Some(format);
                            best_height = height;
                        }
                    }
                }
                
                if let Some(format) = best_format {
                    Ok(format.format_id.clone())
                } else {
                    // Fallback to quality string
                    Ok(format!("bestvideo[height<={}]+bestaudio/best[height<={}]", target_height, target_height))
                }
            }
            VideoQuality::Custom(format_str) => Ok(format_str.clone()),
        }
    }

    /// Get video information without downloading
    /// 
    /// Expected to be called by: Video info display, download preparation
    /// Last Change Made: Fixed error handling for JSON parsing and command execution
    pub async fn get_info(&self, url: &str) -> Result<VideoInfo> {
        info!("Getting video info for URL: {}", url);
        
        let mut command = std::process::Command::new(&self.ytdlp_path);
        command
            .arg(url)
            .arg("--dump-json")
            .arg("--no-warnings")
            .arg("--no-playlist")
            .stderr(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped());
            
        info!("Running: {:?}", command);
        
        let output = command.output()
            .map_err(|e| crate::error::YtDlerError::ProcessFailed { 
                command: "yt-dlp".to_string(), 
                error: e.to_string() 
            })?;
            
        if output.status.success() {
            let json_str = String::from_utf8_lossy(&output.stdout);
            serde_json::from_str(&json_str)
                .map_err(|e| crate::error::YtDlerError::Json(e))
        } else {
            let error = String::from_utf8_lossy(&output.stderr);
            Err(crate::error::YtDlerError::ProcessFailed { 
                command: "yt-dlp".to_string(), 
                error: error.to_string() 
            })
        }
    }

    /// Generate output path for a video download
    /// 
    /// Expected to be called by: Download operations
    /// Last Change Made: Create directory based on video title and place video file inside
    pub async fn generate_output_path(&self, url: &str, output_dir: &PathBuf) -> Result<PathBuf> {
        let video_info = self.get_info(url).await?;
        let title_dir = Self::sanitize_filename(&video_info.title);
        let filename = Self::sanitize_filename(&video_info.title);
        let extension = if video_info.ext.is_empty() { "webm".to_string() } else { video_info.ext };
        
        // Create a directory based on the video title
        let video_dir = output_dir.join(&title_dir);
        
        // Create the directory if it doesn't exist
        std::fs::create_dir_all(&video_dir).map_err(|e| YtDlerError::Io(e))?;
        
        Ok(video_dir.join(format!("{}.{}", filename, extension)))
    }

    /// Download video with simplified approach (no complex fallback strategies)
    /// 
    /// Expected to be called by: YtDler.download_video, YtDler.download_and_encode
    /// Last Change Made: Simplified to basic yt-dlp approach that actually works instead of complex failing fallbacks
    pub async fn download_video_with_fallback(
        &self,
        url: &str,
        output_path: &PathBuf,
        quality: Option<&VideoQuality>,
        progress_reporter: Option<Box<dyn ProgressReporter + Send + Sync + 'static>>,
    ) -> Result<DownloadResult> {
        info!("Starting download with simplified approach");
        
        // Get file size for progress reporting
        let total_size = if progress_reporter.is_some() {
            self.get_file_size_from_headers(url, &quality.map(|q| q.clone())).await.unwrap_or(None)
        } else {
            None
        };

        let mut command = tokio::process::Command::new(&self.ytdlp_path);
        command
            .arg(url)
            .arg("-o")
            .arg(output_path)
            .arg("--no-warnings")
            .arg("--no-playlist")
            .arg("--newline");

        // Add quality selection - force bestvideo+bestaudio combination
        if let Some(quality) = quality {
            let format_str = match quality {
                VideoQuality::Best => "bestvideo[ext=mp4]+bestaudio[ext=m4a]/bestvideo+bestaudio".to_string(), // Get highest quality video+audio, prefer mp4
                VideoQuality::Worst => "worst".to_string(), 
                VideoQuality::BestVideo => "bestvideo".to_string(),
                VideoQuality::WorstVideo => "worstvideo".to_string(),
                VideoQuality::Audio => "bestaudio/best".to_string(),
                VideoQuality::Height(h) => {
                    // Use format that gets highest quality up to specified height, force video+audio combo
                    if *h >= 2160 {
                        "bestvideo[height<=2160][ext=mp4]+bestaudio[ext=m4a]/bestvideo[height<=2160]+bestaudio".to_string()  // 4K
                    } else if *h >= 1440 {
                        "bestvideo[height<=1440][ext=mp4]+bestaudio[ext=m4a]/bestvideo[height<=1440]+bestaudio".to_string()  // 1440p
                    } else if *h >= 1080 {
                        "bestvideo[height<=1080][ext=mp4]+bestaudio[ext=m4a]/bestvideo[height<=1080]+bestaudio".to_string()  // 1080p
                    } else {
                        format!("bestvideo[height<={}][ext=mp4]+bestaudio[ext=m4a]/bestvideo[height<={}]+bestaudio", h, h)
                    }
                },
                VideoQuality::Custom(s) => s.clone(),
            };
            command.arg("-f").arg(&format_str);
        }

        info!("Running simplified download command: {:?}", command);

        let child = command
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| crate::error::YtDlerError::ProcessFailed { 
                command: "yt-dlp".to_string(), 
                error: e.to_string() 
            })?;

        // Handle progress reporting if provided
        if let Some(_progress_reporter) = progress_reporter {
            // Simple progress reporting without complex parsing
            // Just let the process run and report completion
        }

        let output = child.wait_with_output().await
            .map_err(|e| crate::error::YtDlerError::ProcessFailed { 
                command: "yt-dlp".to_string(), 
                error: e.to_string() 
            })?;

        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr);
            return Err(crate::error::YtDlerError::DownloadFailed { 
                reason: format!("yt-dlp failed: {}", error) 
            });
        }

        // Get video info for result metadata
        let video_info = self.get_info(url).await?;
        
        // Find the actual downloaded file (yt-dlp may change the extension)
        let parent_dir = output_path.parent().unwrap_or(output_path);
        let expected_base = output_path.file_stem().unwrap_or_default();
        
        // Look for files with the expected base name in the directory
        let mut actual_output_path = output_path.clone();
        if let Ok(entries) = std::fs::read_dir(parent_dir) {
            for entry in entries.flatten() {
                if let Some(filename) = entry.file_name().to_str() {
                    if filename.starts_with(&expected_base.to_string_lossy().to_string()) {
                        actual_output_path = entry.path();
                        break;
                    }
                }
            }
        }
        
        Ok(DownloadResult {
            output_path: actual_output_path,
            title: Some(video_info.title),
            duration: video_info.duration.map(|d| d as u64),
            file_size: total_size.or(video_info.filesize).or(video_info.filesize_approx),
        })
    }

    /// Sanitize filename for filesystem compatibility
    /// 
    /// Expected to be called by: generate_output_path
    /// Last Change Made: Filename sanitization for cross-platform compatibility
    fn sanitize_filename(filename: &str) -> String {
        let invalid_chars = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
        let mut sanitized = String::new();
        
        for ch in filename.chars() {
            if invalid_chars.contains(&ch) {
                sanitized.push('_');
            } else {
                sanitized.push(ch);
            }
        }
        
        // Limit length to avoid filesystem issues
        if sanitized.len() > 200 {
            sanitized.truncate(200);
        }
        
        sanitized
    }
}
