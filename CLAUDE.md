# Calculadora

Calculadora de mesa para Windows em Rust (eframe/egui 0.31). Textos da interface em português do Brasil.

## Estrutura
- `src/calc.rs` — avaliador de expressões (parser descendente recursivo) e formatação brasileira (`1.234,56`).
- `src/main.rs` — app: lógica das teclas, memória, teclado, histórico, persistência, interface.
- `src/theme.rs` — temas "Moderno" e "RPG" (estilo genérico de menus de JRPG — original, sem elementos de jogos existentes).
- `src/sound.rs` — efeitos sonoros sintetizados, tocados via `PlaySoundW` (winmm).
- `assets/` — ícone (`make_icon.ps1` gera `icon.png` e `icon.ico`); `build.rs` embute o ícone no `.exe`.

## Comandos
- Testes: `cargo test`
- Build final: `cargo build --release` (feche a calculadora antes; o `.exe` fica travado enquanto aberto).

## Instalação local
Depois de um build release, copiar `target\release\calculadora.exe` para
`%LOCALAPPDATA%\Programs\CalculadoraRPG\` — os atalhos "Calculadora RPG" (Área de Trabalho e Menu Iniciar) apontam para lá.

## Convenções
- Dentro da expressão os números usam vírgula decimal, sem separador de milhar, e o sinal `−` (U+2212); use `raw()` para converter valores.
- Dados do usuário ficam em `%APPDATA%\Calculadora\data\app.ron`; não deixar dados de teste lá.
