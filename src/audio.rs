use crate::memory::Memory;
use crate::vm::{AUDIO_BUFFER_SIZE, AUDIO_SAMPLES_PER_SECOND};

use rodio::{ChannelCount, Player, Sample, SampleRate, source::Source};
use std::time::Duration;

/// Configurazione per l'audio
#[derive(Clone)]
pub struct AudioConfig {
    pub sample_rate: u32,
    pub channels: u16,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            sample_rate: AUDIO_SAMPLES_PER_SECOND, // 256 * 60
            channels: 1,
        }
    }
}

impl AudioConfig {
    /// Un buffer da `AUDIO_BUFFER_SIZE` campioni per frame: la frequenza segue il frame rate.
    pub fn for_frame_rate(frame_rate: u32) -> Self {
        Self {
            sample_rate: AUDIO_BUFFER_SIZE as u32 * frame_rate,
            ..Self::default()
        }
    }
}

/// Numero massimo di buffer in coda nel sink (~16 ms ciascuno) prima di scartare i nuovi.
pub const MAX_QUEUED_BUFFERS: usize = 4;

fn should_append(queued_buffers: usize) -> bool {
    queued_buffers < MAX_QUEUED_BUFFERS
}

pub struct AudioHandler {
    config: AudioConfig,
    memory_register_addr: usize,
}

impl AudioHandler {
    pub fn new(memory_register_addr: usize, config: AudioConfig) -> Self {
        Self {
            config,
            memory_register_addr,
        }
    }

    /// Recupera il buffer dalla memoria e lo aggiunge al sink.
    /// I buffer silenziosi vengono accodati comunque, per non perdere la sincronia con il video;
    /// il buffer viene scartato solo se il sink ha già troppi buffer in coda (latenza crescente).
    pub fn append_samples(&self, memory: &Memory, sink: &Player) {
        if !should_append(sink.len()) {
            return;
        }
        let source = SampleBufferSource::new(self.get_sample_buffer(memory), self.config.clone());
        sink.append(source);
    }

    pub fn get_sample_buffer(&self, memory: &Memory) -> [u8; AUDIO_BUFFER_SIZE] {
        let audio_addr = (memory.read_16_bits(self.memory_register_addr) as usize) << 8;
        let sample_buffer = &memory[audio_addr..audio_addr + AUDIO_BUFFER_SIZE];
        let mut arr = [0u8; AUDIO_BUFFER_SIZE];
        arr.copy_from_slice(sample_buffer);
        arr
    }
}

/// Sorgente audio per buffer a dimensione fissa
pub struct SampleBufferSource<const N: usize> {
    buffer: [u8; N],
    index: usize,
    config: AudioConfig,
}

impl<const N: usize> SampleBufferSource<N> {
    pub fn new(buffer: [u8; N], config: AudioConfig) -> Self {
        Self {
            buffer,
            index: 0,
            config,
        }
    }

    /// Converte un sample da u8 (complemento a due) a f32 nell'intervallo -1.0..1.0
    fn convert_sample(sample: u8) -> Sample {
        (sample as i8) as Sample / 128.0
    }
}

impl<const N: usize> Source for SampleBufferSource<N> {
    /// Lunghezza totale dello span; `Some(0)` quando il buffer è esaurito.
    fn current_span_len(&self) -> Option<usize> {
        if self.index >= self.buffer.len() {
            Some(0)
        } else {
            Some(self.buffer.len())
        }
    }

    fn channels(&self) -> ChannelCount {
        ChannelCount::new(self.config.channels).unwrap_or(ChannelCount::MIN)
    }

    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(self.config.sample_rate).unwrap_or(SampleRate::MIN)
    }

    fn total_duration(&self) -> Option<Duration> {
        let samples = self.buffer.len() as u64;
        let duration_nanos = (samples * 1_000_000_000) / (self.config.sample_rate as u64);
        Some(Duration::from_nanos(duration_nanos))
    }
}

impl<const N: usize> Iterator for SampleBufferSource<N> {
    type Item = Sample;

    fn next(&mut self) -> Option<Self::Item> {
        self.buffer.get(self.index).map(|&sample| {
            self.index += 1;
            Self::convert_sample(sample)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convert_sample_is_signed_and_centered_on_zero() {
        assert_eq!(SampleBufferSource::<1>::convert_sample(0x00), 0.0);
        assert!(SampleBufferSource::<1>::convert_sample(0x7F) > 0.0);
        assert!(SampleBufferSource::<1>::convert_sample(0x80) < 0.0);
        assert!(SampleBufferSource::<1>::convert_sample(0xFF) < 0.0);
    }

    #[test]
    fn convert_sample_stays_within_unit_range() {
        assert_eq!(SampleBufferSource::<1>::convert_sample(0x80), -1.0);
        assert!(SampleBufferSource::<1>::convert_sample(0x7F) < 1.0);
    }

    #[test]
    fn source_yields_whole_buffer_then_ends() {
        let mut source = SampleBufferSource::new([0u8, 1, 2, 3], AudioConfig::default());
        assert_eq!(source.current_span_len(), Some(4));
        assert_eq!(source.by_ref().count(), 4);
        assert_eq!(source.current_span_len(), Some(0));
    }

    #[test]
    fn sample_rate_follows_frame_rate() {
        assert_eq!(
            AudioConfig::for_frame_rate(60).sample_rate,
            AUDIO_SAMPLES_PER_SECOND
        );
        assert_eq!(AudioConfig::for_frame_rate(120).sample_rate, 30720);
    }

    #[test]
    fn silent_buffers_are_still_queued_until_limit() {
        assert!(should_append(0));
        assert!(should_append(MAX_QUEUED_BUFFERS - 1));
        assert!(!should_append(MAX_QUEUED_BUFFERS));
    }
}
