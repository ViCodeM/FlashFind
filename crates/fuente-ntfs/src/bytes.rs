//! Lectura segura de enteros little-endian: un disco dañado no debe tumbar el
//! programa, así que todo devuelve `None` si se sale del búfer.

pub(crate) fn u8_en(b: &[u8], pos: usize) -> Option<u8> {
    b.get(pos).copied()
}

pub(crate) fn u16_en(b: &[u8], pos: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(pos..pos + 2)?.try_into().ok()?))
}

pub(crate) fn u32_en(b: &[u8], pos: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(pos..pos + 4)?.try_into().ok()?))
}

pub(crate) fn u64_en(b: &[u8], pos: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(pos..pos + 8)?.try_into().ok()?))
}
