//! A decode that gives its sound block by block.

use paw_engine::AudioData;
use paw_engine::wav::{WavFormat, Writer};

#[test]
fn a_decode_in_blocks_gives_the_sound_of_a_whole_load_in_small_blocks_with_mono_on_both_channels() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ramp.wav");
    let mut writer = Writer::with_channels(&path, 48_000, WavFormat::Float32, 1).unwrap();
    for i in 0..480_000u32 {
        writer.write(f32::from(u16::try_from(i % 1000).unwrap()) / 1000.0).unwrap();
    }
    writer.finish().unwrap();
    let mut left = Vec::new();
    let mut largest = 0;

    AudioData::decode_blocks(&path, |rate, l, r| {
        assert_eq!((rate, l), (48_000, r), "the rate, and mono on both channels");
        largest = largest.max(l.len());
        left.extend_from_slice(l);
        Ok(())
    })
    .unwrap();

    let whole = AudioData::load(&path).unwrap();
    assert!(largest <= 1 << 16, "each block is small: {largest} frames");
    assert_eq!(left.as_slice(), &whole.channels[0][..]);
}
