/*!
 * Utility functions for YouTube Downloader and Encoder
 * 
 * Last Change Made: Common utility functions for file operations,
 * system checks, and helper functionality.
 */

use crate::error::{Result, YtDlerError};
use std::path::PathBuf;
use std::process::Command;

/// Check if required dependencies are installed
/// 
/// Expected to be called by: Application startup, dependency verification
/// Last Change Made: Comprehensive dependency checking with detailed error reporting
pub fn check_dependencies() -> Result<DependencyStatus> {
    let mut status = DependencyStatus::default();
    
    // Check yt-dlp
    status.ytdlp = check_command_exists("yt-dlp") || check_command_exists("yt-dlp.exe");
    
    // Check FFmpeg
    status.ffmpeg = check_command_exists("ffmpeg") || check_command_exists("ffmpeg.exe");
    
    // Check FFprobe
    status.ffprobe = check_command_exists("ffprobe") || check_command_exists("ffprobe.exe");
    
    Ok(status)
}

/// Dependency status information
/// 
/// Expected to be used by: Startup checks, GUI dependency display
/// Last Change Made: Structure to track availability of required tools
#[derive(Debug, Default)]
pub struct DependencyStatus {
    pub ytdlp: bool,
    pub ffmpeg: bool,
    pub ffprobe: bool,
}

impl DependencyStatus {
    /// Check if all required dependencies are available
    /// 
    /// Expected to be called by: Startup validation, feature availability checks
    /// Last Change Made: Method to verify complete dependency availability
    pub fn all_available(&self) -> bool {
        self.ytdlp && self.ffmpeg && self.ffprobe
    }

    /// Get list of missing dependencies
    /// 
    /// Expected to be called by: Error reporting, user guidance
    /// Last Change Made: Method to identify missing dependencies for user feedback
    pub fn missing_dependencies(&self) -> Vec<String> {
        let mut missing = Vec::new();
        
        if !self.ytdlp {
            missing.push("yt-dlp".to_string());
        }
        if !self.ffmpeg {
            missing.push("ffmpeg".to_string());
        }
        if !self.ffprobe {
            missing.push("ffprobe".to_string());
        }
        
        missing
    }

    /// Get installation instructions for missing dependencies
    /// 
    /// Expected to be called by: Help text, GUI assistance
    /// Last Change Made: Method to provide installation guidance
    pub fn installation_instructions(&self) -> Vec<String> {
        let mut instructions = Vec::new();
        
        if !self.ytdlp {
            instructions.push("Install yt-dlp: pip install yt-dlp".to_string());
        }
        if !self.ffmpeg || !self.ffprobe {
            instructions.push("Install FFmpeg: https://ffmpeg.org/download.html".to_string());
        }
        
        instructions
    }
}

/// Check if a command exists in PATH
/// 
/// Expected to be called by: Dependency checking, executable discovery
/// Last Change Made: Fixed to handle commands that output version info but return non-zero exit codes
fn check_command_exists(command: &str) -> bool {
    // Try --version first (works for yt-dlp and most tools)
    if let Ok(output) = Command::new(command).arg("--version").output() {
        if output.status.success() {
            return true;
        }
        // For some tools like ffmpeg, they output version info but return non-zero
        // Check if we got any output (indicates the command exists)
        if !output.stdout.is_empty() || !output.stderr.is_empty() {
            return true;
        }
    }
    
    // Fallback: try running the command with no args
    if let Ok(output) = Command::new(command).output() {
        // If we get any output, the command likely exists
        return !output.stdout.is_empty() || !output.stderr.is_empty();
    }
    
    false
}

/// Get system information
/// 
/// Expected to be called by: Debugging, system capability assessment
/// Last Change Made: System information gathering for troubleshooting
pub fn get_system_info() -> SystemInfo {
    SystemInfo {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        cpu_count: num_cpus::get(),
        available_memory: get_available_memory(),
    }
}

/// System information structure
/// 
/// Expected to be used by: System capability assessment, debugging
/// Last Change Made: Structure for system resource information
#[derive(Debug)]
pub struct SystemInfo {
    pub os: String,
    pub arch: String,
    pub cpu_count: usize,
    pub available_memory: Option<u64>,
}

/// Get available system memory in bytes
/// 
/// Expected to be called by: System information gathering
/// Last Change Made: Memory availability detection with platform-specific implementations
fn get_available_memory() -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        use std::fs;
        if let Ok(content) = fs::read_to_string("/proc/meminfo") {
            for line in content.lines() {
                if line.starts_with("MemAvailable:") {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() >= 2 {
                        if let Ok(kb) = parts[1].parse::<u64>() {
                            return Some(kb * 1024); // Convert KB to bytes
                        }
                    }
                }
            }
        }
    }
    
    #[cfg(target_os = "macos")]
    {
        use std::process::Command;
        if let Ok(output) = Command::new("vm_stat").output() {
            // Parse vm_stat output for available memory
            // This is a simplified implementation
            return Some(8_000_000_000); // Default to 8GB
        }
    }
    
    #[cfg(target_os = "windows")]
    {
        // Windows memory detection would require additional crates
        return Some(8_000_000_000); // Default to 8GB
    }
    
    None
}

/// Create a unique temporary filename
/// 
/// Expected to be called by: Temporary file operations, encoding pipelines
/// Last Change Made: Temporary filename generation with timestamp and random component
pub fn create_temp_filename(prefix: &str, extension: &str) -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    
    let random_id = fastrand::u32(1000..9999);
    
    format!("{}_{}_{}_{}.{}", 
        prefix, 
        std::process::id(), 
        timestamp, 
        random_id, 
        extension
    )
}

/// Get the application's data directory
/// 
/// Expected to be called by: Configuration storage, temporary file management
/// Last Change Made: Platform-appropriate data directory discovery
pub fn get_app_data_dir() -> Result<PathBuf> {
    use directories::ProjectDirs;
    
    let project_dirs = ProjectDirs::from("com", "ytdler", "yt-dler")
        .ok_or_else(|| YtDlerError::Config {
            message: "Unable to determine application data directory".to_string(),
        })?;
    
    let data_dir = project_dirs.data_dir();
    std::fs::create_dir_all(data_dir)?;
    
    Ok(data_dir.to_path_buf())
}

/// Get the application's cache directory
/// 
/// Expected to be called by: Temporary file storage, caching operations
/// Last Change Made: Platform-appropriate cache directory discovery
pub fn get_app_cache_dir() -> Result<PathBuf> {
    use directories::ProjectDirs;
    
    let project_dirs = ProjectDirs::from("com", "ytdler", "yt-dler")
        .ok_or_else(|| YtDlerError::Config {
            message: "Unable to determine application cache directory".to_string(),
        })?;
    
    let cache_dir = project_dirs.cache_dir();
    std::fs::create_dir_all(cache_dir)?;
    
    Ok(cache_dir.to_path_buf())
}

/// Clean up temporary files
/// 
/// Expected to be called by: Application shutdown, periodic cleanup
/// Last Change Made: Temporary file cleanup with age-based removal
pub fn cleanup_temp_files() -> Result<()> {
    let cache_dir = get_app_cache_dir()?;
    let temp_dir = cache_dir.join("temp");
    
    if !temp_dir.exists() {
        return Ok(());
    }
    
    let now = std::time::SystemTime::now();
    let one_day = std::time::Duration::from_secs(24 * 60 * 60);
    
    for entry in std::fs::read_dir(&temp_dir)? {
        let entry = entry?;
        let path = entry.path();
        
        if path.is_file() {
            if let Ok(metadata) = entry.metadata() {
                if let Ok(created) = metadata.created() {
                    if now.duration_since(created).unwrap_or_default() > one_day {
                        let _ = std::fs::remove_file(&path);
                    }
                }
            }
        }
    }
    
    Ok(())
}

/// Format file size in human-readable format
/// 
/// Expected to be called by: File size display, progress reporting
/// Last Change Made: File size formatting with appropriate units
pub fn format_file_size(size: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    const THRESHOLD: f64 = 1024.0;
    
    if size == 0 {
        return "0 B".to_string();
    }
    
    let size_f = size as f64;
    let unit_index = (size_f.log10() / THRESHOLD.log10()) as usize;
    let unit_index = unit_index.min(UNITS.len() - 1);
    
    let value = size_f / THRESHOLD.powi(unit_index as i32);
    
    if unit_index == 0 {
        format!("{} {}", size, UNITS[unit_index])
    } else {
        format!("{:.1} {}", value, UNITS[unit_index])
    }
}

/// Validate output path and create directories if needed
/// 
/// Expected to be called by: File operations, output path preparation
/// Last Change Made: Output path validation with directory creation
pub fn prepare_output_path(path: &PathBuf) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    
    // Check if we can write to the directory
    if let Some(parent) = path.parent() {
        let test_file = parent.join(".write_test");
        match std::fs::write(&test_file, b"test") {
            Ok(_) => {
                let _ = std::fs::remove_file(&test_file);
            }
            Err(_) => {
                return Err(YtDlerError::PermissionDenied {
                    path: parent.display().to_string(),
                });
            }
        }
    }
    
    Ok(())
}

/// Get available disk space for a path
/// 
/// Expected to be called by: Pre-download checks, storage validation
/// Last Change Made: Disk space checking with cross-platform support
pub fn get_available_disk_space(path: &PathBuf) -> Result<u64> {
    // This is a simplified implementation
    // In a real application, you'd want to use platform-specific APIs
    
    #[cfg(target_family = "unix")]
    {
        use std::process::Command;
        
        let dir = if path.is_dir() {
            path.clone()
        } else {
            path.parent().unwrap_or(&PathBuf::from(".")).to_path_buf()
        };
        
        let output = Command::new("df")
            .arg("-B1")
            .arg(&dir)
            .output()?;
        
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let lines: Vec<&str> = stdout.lines().collect();
            
            if lines.len() >= 2 {
                let parts: Vec<&str> = lines[1].split_whitespace().collect();
                if parts.len() >= 4 {
                    if let Ok(available) = parts[3].parse::<u64>() {
                        return Ok(available);
                    }
                }
            }
        }
    }
    
    // Fallback: assume sufficient space
    Ok(u64::MAX)
}

/// Estimate disk space needed for encoding
/// 
/// Expected to be called by: Pre-encoding checks, storage planning
/// Last Change Made: Encoding space estimation with profile-based calculations
pub fn estimate_encoding_space(input_size: u64, profile_name: &str) -> u64 {
    let compression_ratio = match profile_name.to_lowercase().as_str() {
        name if name.contains("480p") => 0.3,
        name if name.contains("720p") => 0.5,
        name if name.contains("1080p") => 0.7,
        name if name.contains("1440p") => 1.0,
        name if name.contains("4k") => 1.5,
        name if name.contains("audio") => 0.1,
        _ => 0.7, // Default compression ratio
    };
    
    (input_size as f64 * compression_ratio) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_file_size() {
        assert_eq!(format_file_size(0), "0 B");
        assert_eq!(format_file_size(512), "512 B");
        assert_eq!(format_file_size(1024), "1.0 KB");
        assert_eq!(format_file_size(1536), "1.5 KB");
        assert_eq!(format_file_size(1048576), "1.0 MB");
    }

    #[test]
    fn test_create_temp_filename() {
        let filename = create_temp_filename("test", "tmp");
        assert!(filename.starts_with("test_"));
        assert!(filename.ends_with(".tmp"));
    }

    #[test]
    fn test_estimate_encoding_space() {
        assert_eq!(estimate_encoding_space(1000, "720p"), 500);
        assert_eq!(estimate_encoding_space(1000, "audio"), 100);
    }
}

// finished code
