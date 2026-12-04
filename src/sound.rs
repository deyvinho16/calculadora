//! Efeitos sonoros estilo menu de RPG, sintetizados em tempo de execução
//! e tocados pela API PlaySound do Windows (sem arquivos de áudio).

use std::f32::consts::TAU;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sfx {
    Click,
    Confirm,
    Error,
    Clear,
    Memory,
}

const RATE: u32 = 22_050;

/// Nota "chiptune" suave: senoide com harmônicos ímpares e envelope curto.
fn tone(out: &mut Vec<f32>, freq: f32, dur: f32, vol: f32) {
    let n = (dur * RATE as f32) as usize;
    let decay = 5.0 / dur;
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let env = (t / 0.003).min(1.0) * (-t * decay).exp();
        let ph = TAU * freq * t;
        let s = ph.sin() + 0.30 * (3.0 * ph).sin() + 0.12 * (5.0 * ph).sin();
        out.push(s * env * vol);
    }
}

fn synth(sfx: Sfx) -> Vec<f32> {
    let mut s = Vec::new();
    match sfx {
        Sfx::Click => tone(&mut s, 1320.0, 0.04, 0.22),
        Sfx::Confirm => {
            tone(&mut s, 880.0, 0.055, 0.22);
            tone(&mut s, 1318.5, 0.055, 0.22);
            tone(&mut s, 1760.0, 0.12, 0.22);
        }
        Sfx::Error => {
            tone(&mut s, 233.0, 0.08, 0.30);
            tone(&mut s, 175.0, 0.16, 0.30);
        }
        Sfx::Clear => {
            tone(&mut s, 1318.5, 0.04, 0.20);
            tone(&mut s, 988.0, 0.04, 0.20);
            tone(&mut s, 659.0, 0.07, 0.20);
        }
        Sfx::Memory => {
            tone(&mut s, 1046.5, 0.045, 0.22);
            tone(&mut s, 1568.0, 0.07, 0.22);
        }
    }
    s
}

/// Monta um arquivo WAV (PCM 16 bits mono) em memória.
fn wav(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + data_len as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes()); // tamanho do bloco fmt
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&1u16.to_le_bytes()); // mono
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 2).to_le_bytes()); // bytes por segundo
    b.extend_from_slice(&2u16.to_le_bytes()); // alinhamento
    b.extend_from_slice(&16u16.to_le_bytes()); // bits por amostra
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for &x in samples {
        let v = (x.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        b.extend_from_slice(&v.to_le_bytes());
    }
    b
}

const ALL: [Sfx; 5] = [Sfx::Click, Sfx::Confirm, Sfx::Error, Sfx::Clear, Sfx::Memory];

fn bank() -> &'static [Vec<u8>; 5] {
    static BANK: OnceLock<[Vec<u8>; 5]> = OnceLock::new();
    BANK.get_or_init(|| ALL.map(|s| wav(&synth(s))))
}

#[cfg(windows)]
mod ffi {
    #[link(name = "winmm")]
    unsafe extern "system" {
        pub fn PlaySoundW(psz: *const u16, hmod: *mut core::ffi::c_void, fdw: u32) -> i32;
    }
    pub const SND_ASYNC: u32 = 0x0001;
    pub const SND_NODEFAULT: u32 = 0x0002;
    pub const SND_MEMORY: u32 = 0x0004;
}

/// Toca o efeito sem bloquear (um som novo interrompe o anterior).
pub fn play(sfx: Sfx) {
    #[cfg(windows)]
    {
        let data = &bank()[ALL.iter().position(|&s| s == sfx).unwrap()];
        // SAFETY: `data` é estático (vive até o fim do programa), como exige SND_MEMORY|SND_ASYNC.
        unsafe {
            ffi::PlaySoundW(
                data.as_ptr().cast(),
                std::ptr::null_mut(),
                ffi::SND_MEMORY | ffi::SND_ASYNC | ffi::SND_NODEFAULT,
            );
        }
    }
    #[cfg(not(windows))]
    let _ = (sfx, bank());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_valido() {
        for s in ALL {
            let w = wav(&synth(s));
            assert_eq!(&w[0..4], b"RIFF");
            assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()) as usize, w.len() - 44);
        }
    }
}
