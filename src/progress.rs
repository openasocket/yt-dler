/*!
 * Progress reporting system for YouTube Downloader and Encoder
 * 
 * Last Change Made: Comprehensive progress reporting trait and implementations
 * for both CLI and GUI interfaces with detailed progress information.
 */

use std::time::{Duration, Instant};

/// Progress information for operations
/// 
/// Expected to be used by: All long-running operations to report progress
/// Last Change Made: Comprehensive progress structure with timing and throughput data
#[derive(Debug, Clone)]
pub struct ProgressInfo {
    /// Current progress (0.0 to 1.0)
    pub progress: f64,
    
    /// Current stage description
    pub stage: String,
    
    /// Detailed message
    pub message: String,
    
    /// Bytes processed so far
    pub bytes_processed: u64,
    
    /// Total bytes (if known)
    pub total_bytes: Option<u64>,
    
    /// Current speed in bytes per second
    pub speed_bps: Option<u64>,
    
    /// Estimated time remaining
    pub eta: Option<Duration>,
    
    /// Operation start time
    pub start_time: Instant,
    
    /// Whether the operation can be cancelled
    pub cancellable: bool,
}

impl ProgressInfo {
    /// Create new progress info
    /// 
    /// Expected to be called by: Operations starting progress reporting
    /// Last Change Made: Constructor with essential progress information
    pub fn new(stage: String, message: String) -> Self {
        Self {
            progress: 0.0,
            stage,
            message,
            bytes_processed: 0,
            total_bytes: None,
            speed_bps: None,
            eta: None,
            start_time: Instant::now(),
            cancellable: true,
        }
    }

    /// Update progress with new values
    /// 
    /// Expected to be called by: Operations during progress updates
    /// Last Change Made: Progress update method with automatic speed calculation
    pub fn update(&mut self, progress: f64, message: Option<String>) {
        self.progress = progress.clamp(0.0, 1.0);
        
        if let Some(msg) = message {
            self.message = msg;
        }
        
        // Calculate speed and ETA if we have byte information
        if let (Some(_total), current) = (self.total_bytes, self.bytes_processed) {
            let elapsed = self.start_time.elapsed();
            if elapsed.as_secs() > 0 {
                self.speed_bps = Some(current / elapsed.as_secs());
                
                if progress > 0.0 {
                    let remaining_progress = 1.0 - progress;
                    let eta_seconds = (elapsed.as_secs_f64() / progress) * remaining_progress;
                    self.eta = Some(Duration::from_secs(eta_seconds as u64));
                }
            }
        }
    }

    /// Update with byte progress
    /// 
    /// Expected to be called by: Download and encoding operations with byte-level progress
    /// Last Change Made: Byte-specific progress update with automatic percentage calculation
    pub fn update_bytes(&mut self, bytes_processed: u64, total_bytes: Option<u64>, message: Option<String>) {
        self.bytes_processed = bytes_processed;
        self.total_bytes = total_bytes;
        
        if let Some(total) = total_bytes {
            if total > 0 {
                self.progress = (bytes_processed as f64 / total as f64).clamp(0.0, 1.0);
            }
        }
        
        if let Some(msg) = message {
            self.message = msg;
        }
        
        // Calculate speed
        let elapsed = self.start_time.elapsed();
        if elapsed.as_secs() > 0 {
            self.speed_bps = Some(bytes_processed / elapsed.as_secs());
            
            if let Some(total) = total_bytes {
                if bytes_processed < total && self.speed_bps.unwrap_or(0) > 0 {
                    let remaining_bytes = total - bytes_processed;
                    let eta_seconds = remaining_bytes / self.speed_bps.unwrap();
                    self.eta = Some(Duration::from_secs(eta_seconds));
                }
            }
        }
    }

    /// Get human-readable speed string
    /// 
    /// Expected to be called by: UI components displaying progress
    /// Last Change Made: Speed formatting utility for user display
    pub fn speed_string(&self) -> String {
        match self.speed_bps {
            Some(speed) => format_bytes_per_second(speed),
            None => "-- B/s".to_string(),
        }
    }

    /// Get human-readable ETA string
    /// 
    /// Expected to be called by: UI components displaying progress
    /// Last Change Made: ETA formatting utility for user display
    pub fn eta_string(&self) -> String {
        match self.eta {
            Some(eta) => format_duration(eta),
            None => "--:--".to_string(),
        }
    }

    /// Get human-readable bytes processed string
    /// 
    /// Expected to be called by: UI components displaying progress
    /// Last Change Made: Bytes formatting utility for user display
    pub fn bytes_string(&self) -> String {
        match self.total_bytes {
            Some(total) => format!("{} / {}", format_bytes(self.bytes_processed), format_bytes(total)),
            None => format_bytes(self.bytes_processed),
        }
    }
}

/// Trait for reporting progress to different interfaces
/// 
/// Expected to be implemented by: CLI progress bars, GUI progress widgets
/// Last Change Made: Progress reporting trait with cancellation support
pub trait ProgressReporter: Send + Sync {
    /// Report progress update
    /// 
    /// Expected to be called by: Operations during progress updates
    /// Last Change Made: Progress update method with structured information
    fn update(&mut self, info: &ProgressInfo);
    
    /// Check if operation should be cancelled
    /// 
    /// Expected to be called by: Operations to check for user cancellation
    /// Last Change Made: Cancellation check method for responsive operations
    fn is_cancelled(&self) -> bool {
        false
    }
    
    /// Mark operation as completed
    /// 
    /// Expected to be called by: Operations when finishing successfully
    /// Last Change Made: Completion notification method
    fn complete(&mut self, message: String);
    
    /// Mark operation as failed
    /// 
    /// Expected to be called by: Operations when encountering errors
    /// Last Change Made: Error notification method
    fn error(&mut self, error: String);
    
    /// Clone the progress reporter (for async operations)
    /// 
    /// Expected to be called by: Operations needing to share progress reporting
    /// Last Change Made: Cloning support for multi-threaded operations
    fn clone_box(&self) -> Box<dyn ProgressReporter>;
}

/// CLI progress reporter using indicatif
/// 
/// Expected to be used by: CLI interface for visual progress display
/// Last Change Made: CLI progress implementation with detailed progress bar
#[derive(Debug)]
pub struct CliProgressReporter {
    bar: indicatif::ProgressBar,
    cancelled: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl CliProgressReporter {
    /// Create new CLI progress reporter
    /// 
    /// Expected to be called by: CLI operations needing progress display
    /// Last Change Made: Constructor with customizable progress bar style
    pub fn new(total_size: Option<u64>) -> Self {
        let bar = match total_size {
            Some(size) => {
                let pb = indicatif::ProgressBar::new(size);
                pb.set_style(
                    indicatif::ProgressStyle::with_template(
                        "{spinner:.green} {msg} [{elapsed_precise}] [{wide_bar:.cyan/blue}] {bytes}/{total_bytes} ({bytes_per_sec}, {eta})"
                    ).unwrap()
                    .progress_chars("#>-")
                );
                pb
            }
            None => {
                let pb = indicatif::ProgressBar::new_spinner();
                pb.set_style(
                    indicatif::ProgressStyle::with_template(
                        "{spinner:.green} {msg} [{elapsed_precise}] {bytes} ({bytes_per_sec})"
                    ).unwrap()
                );
                pb
            }
        };

        Self {
            bar,
            cancelled: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        }
    }

    /// Enable cancellation support
    /// 
    /// Expected to be called by: CLI operations that support user cancellation
    /// Last Change Made: Cancellation setup with signal handling
    pub fn enable_cancellation(&self) {
        let cancelled = self.cancelled.clone();
        
        // Set up Ctrl+C handler
        ctrlc::set_handler(move || {
            cancelled.store(true, std::sync::atomic::Ordering::Relaxed);
        }).expect("Error setting Ctrl-C handler");
    }
}

impl ProgressReporter for CliProgressReporter {
    fn update(&mut self, info: &ProgressInfo) {
        self.bar.set_message(format!("{}: {}", info.stage, info.message));
        
        if let Some(total) = info.total_bytes {
            self.bar.set_length(total);
            self.bar.set_position(info.bytes_processed);
        } else {
            self.bar.inc(1);
        }
    }

    fn is_cancelled(&self) -> bool {
        self.cancelled.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn complete(&mut self, message: String) {
        self.bar.finish_with_message(message);
    }

    fn error(&mut self, error: String) {
        self.bar.abandon_with_message(format!("Error: {}", error));
    }

    fn clone_box(&self) -> Box<dyn ProgressReporter> {
        Box::new(CliProgressReporter {
            bar: self.bar.clone(),
            cancelled: self.cancelled.clone(),
        })
    }
}

/// No-op progress reporter for silent operations
/// 
/// Expected to be used by: Batch operations, testing, background tasks
/// Last Change Made: Silent progress implementation for non-interactive scenarios
#[derive(Debug, Default)]
pub struct NoOpProgressReporter;

impl ProgressReporter for NoOpProgressReporter {
    fn update(&mut self, _info: &ProgressInfo) {}
    fn complete(&mut self, _message: String) {}
    fn error(&mut self, _error: String) {}
    fn clone_box(&self) -> Box<dyn ProgressReporter> {
        Box::new(NoOpProgressReporter)
    }
}

/// Format bytes in human-readable format
/// 
/// Expected to be called by: Progress display utilities
/// Last Change Made: Bytes formatting with appropriate units (B, KB, MB, GB, etc.)
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    const THRESHOLD: f64 = 1024.0;
    
    if bytes == 0 {
        return "0 B".to_string();
    }
    
    let bytes_f = bytes as f64;
    let unit_index = (bytes_f.log10() / THRESHOLD.log10()) as usize;
    let unit_index = unit_index.min(UNITS.len() - 1);
    
    let value = bytes_f / THRESHOLD.powi(unit_index as i32);
    
    if unit_index == 0 {
        format!("{} {}", bytes, UNITS[unit_index])
    } else {
        format!("{:.1} {}", value, UNITS[unit_index])
    }
}

/// Format bytes per second in human-readable format
/// 
/// Expected to be called by: Progress display utilities
/// Last Change Made: Speed formatting with appropriate units and "/s" suffix
pub fn format_bytes_per_second(bps: u64) -> String {
    format!("{}/s", format_bytes(bps))
}

/// Format duration in human-readable format
/// 
/// Expected to be called by: Progress display utilities
/// Last Change Made: Duration formatting with hours:minutes:seconds format
pub fn format_duration(duration: Duration) -> String {
    let total_seconds = duration.as_secs();
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    
    if hours > 0 {
        format!("{:02}:{:02}:{:02}", hours, minutes, seconds)
    } else {
        format!("{:02}:{:02}", minutes, seconds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(1048576), "1.0 MB");
    }

    #[test]
    fn test_format_duration() {
        assert_eq!(format_duration(Duration::from_secs(30)), "00:30");
        assert_eq!(format_duration(Duration::from_secs(90)), "01:30");
        assert_eq!(format_duration(Duration::from_secs(3661)), "01:01:01");
    }
}

// finished code
