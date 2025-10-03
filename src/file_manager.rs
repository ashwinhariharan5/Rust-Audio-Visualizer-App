use hound::{WavSpec, WavWriter};
use std::fs;
use std::path::Path;

pub fn save_wav(file_name: &str, buffer: &[f32], sample_rate: u32) -> Result<(), Box<dyn std::error::Error>> {
    // This is still hardcoded to match the configuration of the microphone on my laptop
    let spec = WavSpec {
        channels: 1,
        sample_rate: sample_rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let path = Path::new("recordings").join(file_name).with_extension("wav");
    // Create a wav file using the data in recording_buffer
    let mut writer = WavWriter::create(path, spec)?;
    for &sample in buffer {
        writer.write_sample(sample)?;
    }
    writer.finalize()?;
    Ok(())
}

pub fn list_recordings() -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let path = Path::new("recordings");
    // entries is created by mapping each entry in an iterator of Result<DirEntry, Error> to the name of the file, and then collecting them into a vector of strings
    let entries = fs::read_dir(path)?
        .filter_map(|e| e.ok().map(|entry| entry.file_name().to_string_lossy().into_owned()))
        .collect();
    Ok(entries)
}

pub fn delete_recording(file_name: &str) -> Result<(), Box<dyn std::error::Error>> {
    let path = Path::new("recordings").join(file_name);
    fs::remove_file(path)?;
    Ok(())
}