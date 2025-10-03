use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use hound::WavReader;
use std::path::Path;
use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};

pub fn play_wav(file_name: &str) -> Result<(), Box<dyn std::error::Error>> {
    let path = Path::new("recordings").join(file_name);
    let mut reader = WavReader::open(path)?;
    let samples: Vec<f32> = reader.samples::<f32>().map(|s| s.unwrap()).collect(); // Each sample is a Result, so we unwrap it, and collect into a vector
    let spec = reader.spec();

    let host = cpal::default_host();
    let device = host.default_output_device().expect("No speakers found");
    
    let config = cpal::StreamConfig {
        channels: spec.channels,
        sample_rate: cpal::SampleRate(spec.sample_rate),
        buffer_size: cpal::BufferSize::Default,
    };

    let sample_index = Arc::new(AtomicUsize::new(0));
    let total_samples = samples.len();
    let sample_index_clone = sample_index.clone();

    // Create an audio stream to send samples to speakers
    let stream = device.build_output_stream(
        &config,
        move |data: &mut [f32], _: &cpal::OutputCallbackInfo| { // Callback function which is called whenever the speakers are ready for more data
            // We copy samples from our samples vector into the data buffer, which is used to play the sound
            for sample in data.iter_mut() {
                let idx = sample_index_clone.fetch_add(1, Ordering::Relaxed);
                if idx < total_samples {
                    *sample = samples[idx];
                } else {
                    *sample = 0.0; // Silence after playback ends
                }
            }
        },
        |err| eprintln!("Playback error: {}", err),
        None,
    )?;
    stream.play()?;

    // The callback is executed in a separate thread, but we need the current thread to keep going until playback is complete so we don't drop the stream
    // To keep the stream alive while we can use std::thread::sleep, and we can avoid wasting resources by constantly checking if sample_index is less than total_samples
    while sample_index.load(Ordering::Relaxed) < total_samples {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }

    Ok(())
}