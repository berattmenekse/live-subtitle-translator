use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use windows::Win32::System::SystemInformation::GetLocalTime;

/// Appends finished translations to a plain text file, one file per day:
/// `<folder>/translations-YYYY-MM-DD.txt`.
///
/// ```text
/// [14:03:21] Bugün değişkenleri öğreneceğiz.
///            Today we will learn about variables.
/// ```
///
/// Every line is flushed right away, so nothing is lost if the app is closed
/// or crashes. The file is closed when the writer is dropped.
pub struct Transcript {
    writer: BufWriter<File>,
    day: (u16, u16, u16),
    folder: PathBuf,
    include_original: bool,
}

impl Transcript {
    pub fn open(folder: &Path, include_original: bool) -> io::Result<Self> {
        let now = local_time();
        let mut transcript = Self {
            writer: open_day_file(folder, now.day)?,
            day: now.day,
            folder: folder.to_path_buf(),
            include_original,
        };
        writeln!(transcript.writer, "\n--- {} ---", now.clock)?;
        transcript.writer.flush()?;
        Ok(transcript)
    }

    pub fn write(&mut self, translation: &str, original: &str) -> io::Result<()> {
        let now = local_time();
        // Long sessions past midnight continue in the next day's file.
        if now.day != self.day {
            self.writer = open_day_file(&self.folder, now.day)?;
            self.day = now.day;
        }
        writeln!(self.writer, "[{}] {}", now.clock, translation.trim())?;
        if self.include_original && !original.trim().is_empty() {
            writeln!(self.writer, "{:11}{}", "", original.trim())?;
        }
        self.writer.flush()
    }
}

fn open_day_file(folder: &Path, (year, month, day): (u16, u16, u16)) -> io::Result<BufWriter<File>> {
    fs::create_dir_all(folder)?;
    let path = folder.join(format!("translations-{year:04}-{month:02}-{day:02}.txt"));
    let file = OpenOptions::new().create(true).append(true).open(path)?;
    Ok(BufWriter::new(file))
}

struct Now {
    day: (u16, u16, u16),
    clock: String,
}

fn local_time() -> Now {
    let t = unsafe { GetLocalTime() };
    Now {
        day: (t.wYear, t.wMonth, t.wDay),
        clock: format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_translation_and_original() {
        let dir = std::env::temp_dir().join("lst-transcript-test");
        let _ = fs::remove_dir_all(&dir);
        {
            let mut transcript = Transcript::open(&dir, true).unwrap();
            transcript.write("Merhaba dünya", "Hello world").unwrap();
        }
        let file = fs::read_dir(&dir).unwrap().next().unwrap().unwrap().path();
        let text = fs::read_to_string(file).unwrap();
        assert!(text.contains("] Merhaba dünya\n"));
        assert!(text.contains("           Hello world\n"));
        let _ = fs::remove_dir_all(&dir);
    }
}
