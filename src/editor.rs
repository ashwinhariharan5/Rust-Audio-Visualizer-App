use hound::{WavReader, WavWriter, WavSpec};
use rustfft::{FftPlanner, num_complex::Complex};
use std::path::Path;

pub fn edit_wav(
    original_file: &str,
    min_freq: f32,
    max_freq: f32,
    new_file: &str,
    sample_rate: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = Path::new("recordings").join(original_file);
    let mut reader = WavReader::open(path)?;
    let mut samples: Vec<f32> = reader.samples::<f32>().map(|s| s.unwrap()).collect();

    let buffer_size = crate::BUFFER_SIZE;
    let hop_size = buffer_size / 2;
    let mut planner = FftPlanner::new();
    let fft = planner.plan_fft_forward(buffer_size);
    let ifft = planner.plan_fft_inverse(buffer_size);

    // Pad the samples with hop_size zeros on both ends to handle edge effects
    let pad = vec![0.0f32; hop_size];
    samples.splice(0..0, pad.clone());
    samples.extend(pad);

    // Prepare output buffer
    let mut edited_samples = vec![0.0f32; samples.len()];

    let mut buffer = vec![Complex::new(0.0, 0.0); buffer_size];

    // Hann window
    let hann: Vec<f32> = (0..buffer_size)
        .map(|j| 0.5 - 0.5 * ((2.0 * std::f32::consts::PI * j as f32) / (buffer_size as f32 - 1.0)).cos())
        .collect();

    // Number of hops
    let num_hops = ((samples.len() - buffer_size) / hop_size) + 1;

    for i in 0..=num_hops {
        let start = i * hop_size;
        let end = start + buffer_size;
        if end > samples.len() {
            break;
        }

        // Apply window to chunk
        for j in 0..buffer_size {
            buffer[j] = Complex::new(samples[start + j] * hann[j], 0.0);
        }
        
        fft.process(&mut buffer);
        remove_frequencies(&mut buffer, sample_rate, min_freq, max_freq, buffer_size);
        ifft.process(&mut buffer);

        // Add to output (with normalization)
        for j in 0..buffer_size {
            edited_samples[start + j] += buffer[j].re / buffer_size as f32;
        }
    }

    // Trim padding
    edited_samples.drain(0..hop_size);
    edited_samples.truncate(edited_samples.len() - hop_size);

    // Write to file
    let spec = WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let new_path = Path::new("recordings").join(new_file).with_extension("wav");
    let mut writer = WavWriter::create(new_path, spec)?;
    for sample in edited_samples {
        writer.write_sample(sample)?;
    }
    writer.finalize()?;

    Ok(())
}

fn remove_frequencies(buffer: &mut [Complex<f32>], sample_rate: u32, min_freq: f32, max_freq: f32, buffer_size: usize) {
    let resolution = sample_rate as f32 / buffer_size as f32; // resolution is the number of Hz per frequency bin
    let actual_min = min_freq.min(max_freq); // Swap if user inputted backward
    let actual_max = min_freq.max(max_freq);
    for k in 0..=buffer_size / 2 { // We only need to loop over the first half of bins, since the fft is symmetric
        let freq = k as f32 * resolution; // Center frequency of the bin
        let bin_low = freq - resolution / 2.0; // Approximate low end of bin range
        let bin_high = freq + resolution / 2.0; // Approximate high end
        if bin_high > actual_min && bin_low < actual_max { // Overlap check
            buffer[k] = Complex::new(0.0, 0.0);
            if k != 0 && k != buffer_size / 2 {
                buffer[buffer_size - k] = Complex::new(0.0, 0.0);
            }
        }
    }
}