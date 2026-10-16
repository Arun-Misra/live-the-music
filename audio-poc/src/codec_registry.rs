use std::sync::OnceLock;

use symphonia::{core::codecs::registry::CodecRegistry, default::register_enabled_codecs};
use symphonia_adapter_libopus::OpusDecoder;

static CODEC_REGISTRY: OnceLock<CodecRegistry> = OnceLock::new();

pub(crate) fn get_codec_registry() -> &'static CodecRegistry {
    CODEC_REGISTRY.get_or_init(|| {
        let mut registry = CodecRegistry::new();
        register_enabled_codecs(&mut registry);
        registry.register_audio_decoder::<OpusDecoder>();
        registry
    })
}
#[cfg(test)]
mod tests {
    use super::get_codec_registry;
    use symphonia::core::codecs::audio::well_known::CODEC_ID_OPUS;

    #[test]
    fn opus_decoder_is_registered_alongside_enabled_symphonia_codecs() {
        assert!(
            get_codec_registry()
                .get_audio_decoder(CODEC_ID_OPUS)
                .is_some(),
            "the custom registry should include the Opus adapter"
        );
    }
}
