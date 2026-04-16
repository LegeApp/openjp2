//! Explicit options for HT codeblock decoding (no ambient global policy).

/// Options passed into the HT codeblock decoder entrypoint.
///
/// `cleanup_only` mirrors the guidance document: when set, decoding may restrict
/// itself to the cleanup pass where the codestream semantics allow it.
#[derive(Clone, Copy, Debug, Default)]
pub struct HtDecodeOptions {
    /// Reserved for future explicit cleanup-only policy; currently unused.
    pub cleanup_only: bool,
}
