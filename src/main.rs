#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod calc;
mod sound;
mod theme;

use calc::{AngleMode, evaluate, format_number};
use sound::Sfx;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Key, Layout, Margin, RichText,
    Stroke, Vec2,
};
use theme::Theme;

const BASE_W: f32 = 360.0;
const HIST_W: f32 = 240.0;
const STD_H: f32 = 630.0;
const SCI_H: f32 = 790.0;
const MEM_H: f32 = 30.0;
const MAX_HISTORY: usize = 100;

const BINARY_OPS: &[char] = &['+', '−', '×', '÷', '^'];
const FUNCS: &[&str] = &["sin(", "cos(", "tan(", "ln(", "log(", "√("];

#[derive(Clone, Copy)]
enum Kind {
    Num,
    Op,
    Func,
    Eq,
    Clear,
    Mem { enabled: bool },
}

type Btn = (&'static str, &'static str, Kind);

/// Botões de memória: (rótulo, dica com atalho).
const MEM_KEYS: &[(&str, &str)] = &[
    ("MC", "Limpar memória (Ctrl+L)"),
    ("MR", "Recuperar memória (Ctrl+R)"),
    ("M+", "Somar à memória (Ctrl+P)"),
    ("M−", "Subtrair da memória (Ctrl+Q)"),
    ("MS", "Guardar na memória (Ctrl+M)"),
];

const SCI_ROWS: &[&[Btn]] = &[
    &[("sin", "sin(", Kind::Func), ("cos", "cos(", Kind::Func), ("tan", "tan(", Kind::Func), ("π", "π", Kind::Func)],
    &[("ln", "ln(", Kind::Func), ("log", "log(", Kind::Func), ("√", "√(", Kind::Func), ("e", "e", Kind::Func)],
    &[("(", "(", Kind::Func), (")", ")", Kind::Func), ("x²", "²", Kind::Func), ("xʸ", "^", Kind::Func)],
];

const STD_ROWS: &[&[Btn]] = &[
    &[("C", "C", Kind::Clear), ("⌫", "⌫", Kind::Func), ("%", "%", Kind::Func), ("÷", "÷", Kind::Op)],
    &[("7", "7", Kind::Num), ("8", "8", Kind::Num), ("9", "9", Kind::Num), ("×", "×", Kind::Op)],
    &[("4", "4", Kind::Num), ("5", "5", Kind::Num), ("6", "6", Kind::Num), ("−", "−", Kind::Op)],
    &[("1", "1", Kind::Num), ("2", "2", Kind::Num), ("3", "3", Kind::Num), ("+", "+", Kind::Op)],
    &[("±", "±", Kind::Num), ("0", "0", Kind::Num), (",", ",", Kind::Num), ("=", "=", Kind::Eq)],
];

struct HistItem {
    expr: String,
    display: String,
    value: f64,
}

struct App {
    expr: String,
    last_expr: String,
    value: Option<f64>,
    just_evaluated: bool,
    error: Option<String>,
    history: Vec<HistItem>,
    scientific: bool,
    show_history: bool,
    angle: AngleMode,
    theme: Theme,
    memory: Option<f64>,
    sound: bool,
}

impl Default for App {
    fn default() -> Self {
        Self {
            expr: String::new(),
            last_expr: String::new(),
            value: None,
            just_evaluated: false,
            error: None,
            history: Vec::new(),
            scientific: false,
            show_history: false,
            angle: AngleMode::Deg,
            theme: Theme::Rpg,
            memory: None,
            sound: true,
        }
    }
}

/// Número no formato usado dentro da expressão (sem separador de milhar, com "−").
fn raw(v: f64) -> String {
    format_number(v, false).replace('-', "−")
}

/// Converte uma tecla digitada/colada na tecla da calculadora.
fn map_char(ch: char) -> Option<&'static str> {
    const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
    Some(match ch {
        '0'..='9' => DIGITS[ch as usize - '0' as usize],
        '+' => "+",
        '-' | '−' => "−",
        '*' | 'x' | 'X' | '×' => "×",
        '/' | '÷' => "÷",
        '^' => "^",
        '%' => "%",
        '!' => "!",
        '(' => "(",
        ')' => ")",
        '.' | ',' => ",",
        '=' => "=",
        'p' | 'π' => "π",
        'e' => "e",
        's' => "sin(",
        'c' => "cos(",
        't' => "tan(",
        'l' => "ln(",
        'r' | '√' => "√(",
        '²' => "²",
        _ => return None,
    })
}

/// Início (em índice de char) do número no fim da expressão.
fn trailing_number_start(chars: &[char]) -> usize {
    let mut i = chars.len();
    while i > 0 && (chars[i - 1].is_ascii_digit() || chars[i - 1] == ',') {
        i -= 1;
    }
    i
}

fn ends_with_value(expr: &str) -> bool {
    matches!(expr.chars().last(), Some(c) if c.is_ascii_digit() || ")πe%²!".contains(c))
}

impl App {
    fn clear(&mut self) {
        self.expr.clear();
        self.last_expr.clear();
        self.value = None;
        self.just_evaluated = false;
        self.error = None;
    }

    /// Ao continuar após "=", decide se começa do zero ou usa o resultado.
    fn continue_from_result(&mut self, keep: bool) {
        if self.just_evaluated {
            if !keep {
                self.expr.clear();
            }
            self.last_expr.clear();
            self.just_evaluated = false;
        }
    }

    fn press(&mut self, key: &str) {
        self.error = None;
        match key {
            "C" => self.clear(),
            "⌫" => {
                if self.just_evaluated {
                    self.clear();
                } else if let Some(f) = FUNCS.iter().find(|f| self.expr.ends_with(*f)) {
                    let n = self.expr.len() - f.len();
                    self.expr.truncate(n);
                } else {
                    self.expr.pop();
                }
            }
            "=" => self.equals(),
            "±" => self.negate(),
            "," => {
                self.continue_from_result(false);
                let chars: Vec<char> = self.expr.chars().collect();
                let start = trailing_number_start(&chars);
                if chars[start..].contains(&',') {
                    return;
                }
                if start == chars.len() {
                    if ends_with_value(&self.expr) {
                        return;
                    }
                    self.expr.push('0');
                }
                self.expr.push(',');
            }
            "+" | "−" | "×" | "÷" | "^" => {
                self.continue_from_result(true);
                let op = key.chars().next().unwrap();
                let last = self.expr.chars().last();
                match last {
                    None => {
                        if op == '−' {
                            self.expr.push(op);
                        } else {
                            self.expr.push('0');
                            self.expr.push(op);
                        }
                    }
                    Some('(') => {
                        if op == '−' {
                            self.expr.push(op);
                        }
                    }
                    Some(l) if BINARY_OPS.contains(&l) => {
                        if op == '−' && "×÷^".contains(l) {
                            self.expr.push(op);
                        } else {
                            // troca o operador (inclusive um "×−" pendente)
                            while self.expr.chars().last().is_some_and(|c| BINARY_OPS.contains(&c)) {
                                self.expr.pop();
                            }
                            if self.expr.is_empty() {
                                self.expr.push('0');
                            }
                            self.expr.push(op);
                        }
                    }
                    Some(_) => self.expr.push(op),
                }
            }
            "%" | "²" | "!" => {
                self.continue_from_result(true);
                if ends_with_value(&self.expr) {
                    self.expr.push_str(key);
                }
            }
            ")" => {
                self.continue_from_result(true);
                let open = self.expr.matches('(').count();
                let close = self.expr.matches(')').count();
                if open > close && ends_with_value(&self.expr) {
                    self.expr.push(')');
                }
            }
            _ => {
                // dígitos, π, e, "(" e funções
                self.continue_from_result(false);
                self.expr.push_str(key);
            }
        }
    }

    fn negate(&mut self) {
        if self.just_evaluated {
            if let Some(v) = self.value {
                let v = -v;
                self.value = Some(v);
                self.expr = raw(v);
            }
            return;
        }
        let mut chars: Vec<char> = self.expr.chars().collect();
        let start = trailing_number_start(&chars);
        let unary_minus_before = start > 0
            && chars[start - 1] == '−'
            && (start == 1 || "+−×÷^(".contains(chars[start - 2]));
        if unary_minus_before {
            chars.remove(start - 1);
        } else {
            chars.insert(start, '−');
        }
        self.expr = chars.into_iter().collect();
    }

    fn equals(&mut self) {
        if self.expr.is_empty() || self.just_evaluated {
            return;
        }
        match evaluate(&self.expr, self.angle) {
            Ok(v) => {
                let mut shown = self.expr.clone();
                let open = shown.matches('(').count();
                let close = shown.matches(')').count();
                for _ in close..open {
                    shown.push(')');
                }
                self.history.push(HistItem {
                    expr: shown.clone(),
                    display: format_number(v, true),
                    value: v,
                });
                if self.history.len() > MAX_HISTORY {
                    self.history.remove(0);
                }
                self.last_expr = format!("{shown} =");
                self.expr = raw(v);
                self.value = Some(v);
                self.just_evaluated = true;
            }
            Err(e) => self.error = Some(e),
        }
    }

    /// Tecla pressionada pelo usuário (botão ou teclado): executa e toca o som.
    fn input(&mut self, key: &str) {
        self.press(key);
        let sfx = if self.error.is_some() {
            Sfx::Error
        } else {
            match key {
                "=" => Sfx::Confirm,
                "C" => Sfx::Clear,
                _ => Sfx::Click,
            }
        };
        self.play(sfx);
    }

    fn play(&self, sfx: Sfx) {
        if self.sound {
            sound::play(sfx);
        }
    }

    /// Valor atual (resultado ou expressão avaliada), para a memória.
    fn current_value(&mut self) -> Option<f64> {
        if self.just_evaluated {
            return self.value;
        }
        if self.expr.is_empty() {
            return Some(0.0);
        }
        match evaluate(&self.expr, self.angle) {
            Ok(v) => Some(v),
            Err(e) => {
                self.error = Some(e);
                None
            }
        }
    }

    fn memory_op(&mut self, op: &str) {
        self.error = None;
        match op {
            "MC" => self.memory = None,
            "MR" => {
                let Some(m) = self.memory else { return };
                let chars: Vec<char> = self.expr.chars().collect();
                let start = trailing_number_start(&chars);
                if self.just_evaluated || self.expr.is_empty() {
                    self.last_expr = "Memória =".into();
                    self.expr = raw(m);
                    self.value = Some(m);
                    self.just_evaluated = true;
                } else if start < chars.len() {
                    // substitui o número que está sendo digitado
                    self.expr = chars[..start].iter().collect::<String>() + &raw(m);
                } else {
                    if ends_with_value(&self.expr) {
                        self.expr.push('×');
                    }
                    self.expr.push_str(&raw(m));
                }
            }
            _ => {
                let Some(v) = self.current_value() else { return };
                let m = self.memory.unwrap_or(0.0);
                self.memory = Some(match op {
                    "M+" => m + v,
                    "M−" => m - v,
                    _ => v, // MS
                });
                if !self.just_evaluated && !self.expr.is_empty() {
                    self.last_expr = format!("{} =", self.expr);
                }
                self.expr = raw(v);
                self.value = Some(v);
                self.just_evaluated = true;
            }
        }
    }

    fn memory_input(&mut self, op: &str) {
        self.memory_op(op);
        let sfx = if self.error.is_some() { Sfx::Error } else { Sfx::Memory };
        self.play(sfx);
    }

    /// Cola texto: entende "sin(30)", "sqrt", "1.234,56" etc.
    fn paste(&mut self, text: &str) {
        let both = text.contains('.') && text.contains(',');
        let lower = text.to_lowercase();
        let mut rest = lower.as_str();
        while let Some(ch) = rest.chars().next() {
            let named = [("sqrt", "√("), ("sin", "sin("), ("cos", "cos("), ("tan", "tan("), ("log", "log("), ("ln", "ln("), ("pi", "π")]
                .into_iter()
                .find(|(name, _)| rest.starts_with(name));
            if let Some((name, key)) = named {
                rest = &rest[name.len()..];
                if key.ends_with('(') {
                    rest = rest.strip_prefix('(').unwrap_or(rest);
                }
                self.press(key);
                continue;
            }
            rest = &rest[ch.len_utf8()..];
            if both && ch == '.' {
                continue; // separador de milhar
            }
            if let Some(key) = map_char(ch) {
                self.press(key);
            }
        }
        self.play(Sfx::Click);
    }

    /// Texto que vai para a área de transferência no Ctrl+C.
    fn copy_text(&self) -> String {
        if self.just_evaluated {
            self.value.map(|v| format_number(v, false)).unwrap_or_default()
        } else {
            self.expr.replace('−', "-")
        }
    }

    fn handle_keyboard(&mut self, ctx: &egui::Context) {
        let events = ctx.input(|i| i.events.clone());
        for ev in events {
            match ev {
                egui::Event::Text(_) if ctx.input(|i| i.modifiers.ctrl) => {}
                egui::Event::Text(t) => {
                    for ch in t.chars() {
                        if let Some(key) = map_char(ch) {
                            self.input(key);
                        }
                    }
                }
                egui::Event::Paste(t) => self.paste(&t),
                egui::Event::Copy => {
                    ctx.copy_text(self.copy_text());
                    self.play(Sfx::Memory);
                }
                egui::Event::Key { key, pressed: true, modifiers, .. } => match key {
                    Key::Enter => self.input("="),
                    Key::Backspace => self.input("⌫"),
                    Key::Escape | Key::Delete => self.input("C"),
                    Key::H if modifiers.ctrl => self.toggle_history(ctx),
                    Key::T if modifiers.ctrl => self.toggle_theme(ctx),
                    Key::M if modifiers.ctrl => self.memory_input("MS"),
                    Key::R if modifiers.ctrl => self.memory_input("MR"),
                    Key::P if modifiers.ctrl => self.memory_input("M+"),
                    Key::Q if modifiers.ctrl => self.memory_input("M−"),
                    Key::L if modifiers.ctrl => self.memory_input("MC"),
                    _ => {}
                },
                _ => {}
            }
        }
    }

    fn resize(&self, ctx: &egui::Context) {
        let w = BASE_W + if self.show_history { HIST_W } else { 0.0 };
        let h = if self.scientific { SCI_H } else { STD_H };
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(w, h)));
    }

    fn toggle_history(&mut self, ctx: &egui::Context) {
        self.show_history = !self.show_history;
        self.resize(ctx);
    }

    fn toggle_theme(&mut self, ctx: &egui::Context) {
        self.theme = self.theme.toggled();
        apply_style(ctx, self.theme);
    }

    /// Moldura de painel no estilo do tema atual.
    fn panel<R>(
        &self,
        ui: &mut egui::Ui,
        radius: u8,
        margin: Margin,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> egui::InnerResponse<R> {
        match self.theme {
            Theme::Moderno => egui::Frame::new()
                .fill(self.theme.pal().panel)
                .corner_radius(CornerRadius::same(radius))
                .inner_margin(margin)
                .show(ui, add),
            Theme::Rpg => {
                let slot = ui.painter().add(egui::Shape::Noop);
                let r = egui::Frame::new().inner_margin(margin).show(ui, add);
                let shapes = theme::rpg_window(r.response.rect, theme::WIN_TOP, theme::WIN_BOTTOM, false);
                ui.painter().set(slot, egui::Shape::Vec(shapes));
                r
            }
        }
    }

    /// Label que, no tema RPG, ganha sombra.
    fn text(&self, ui: &mut egui::Ui, s: &str, font: FontId, color: Color32) {
        // o "−" da Bahnschrift fica baixo demais; o hífen dela é centralizado
        let fixed;
        let s = if self.theme == Theme::Rpg {
            fixed = s.replace('−', "-");
            fixed.as_str()
        } else {
            s
        };
        let slot = ui.painter().add(egui::Shape::Noop);
        let r = ui.label(RichText::new(s).font(font.clone()).color(color));
        if self.theme == Theme::Rpg {
            let pos = r.rect.left_top() + Vec2::new(2.0, 2.0);
            let shadow = ui.fonts(|f| {
                egui::Shape::text(f, pos, Align2::LEFT_TOP, s, font, Color32::from_black_alpha(210))
            });
            ui.painter().set(slot, shadow);
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let p = self.theme.pal();
        ui.horizontal(|ui| {
            let mut changed = false;
            changed |= ui.selectable_value(&mut self.scientific, false, "Padrão").changed();
            changed |= ui.selectable_value(&mut self.scientific, true, "Científica").changed();
            if changed {
                self.resize(ui.ctx());
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = if self.show_history { "Histórico ◂" } else { "Histórico ▸" };
                if ui.selectable_label(self.show_history, label).clicked() {
                    self.toggle_history(ui.ctx());
                }
                if ui
                    .button(RichText::new("✦").color(p.accent))
                    .on_hover_text("Trocar tema (Ctrl+T)")
                    .clicked()
                {
                    self.toggle_theme(ui.ctx());
                }
                let (note, tip) = if self.sound {
                    (RichText::new("♪").color(p.accent), "Som ligado (clique para desligar)")
                } else {
                    (RichText::new("♪").color(p.muted.gamma_multiply(0.5)).strikethrough(), "Som desligado (clique para ligar)")
                };
                if ui.button(note).on_hover_text(tip).clicked() {
                    self.sound = !self.sound;
                    self.play(Sfx::Confirm);
                }
                if self.scientific {
                    let txt = match self.angle {
                        AngleMode::Deg => "DEG",
                        AngleMode::Rad => "RAD",
                    };
                    if ui
                        .button(RichText::new(txt).color(p.accent).strong())
                        .on_hover_text("Alternar graus / radianos")
                        .clicked()
                    {
                        self.angle = match self.angle {
                            AngleMode::Deg => AngleMode::Rad,
                            AngleMode::Rad => AngleMode::Deg,
                        };
                    }
                }
            });
        });
    }

    fn display(&self, ui: &mut egui::Ui) {
        let p = self.theme.pal();
        let t = self.theme;
        self.panel(ui, 18, Margin::symmetric(18, 14), |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_height(128.0);
            let area = ui.max_rect();
            if let Some(m) = self.memory {
                let txt = format!("M  {}", tail(&format_number(m, true), 14));
                let pos = area.left_bottom();
                let font = t.font(13.0, false);
                match t {
                    Theme::Rpg => theme::shadow_text(ui.painter(), pos, Align2::LEFT_BOTTOM, &txt, font, p.accent),
                    Theme::Moderno => {
                        ui.painter().text(pos, Align2::LEFT_BOTTOM, txt, font, p.accent);
                    }
                }
            }
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                // linha de cima: expressão anterior
                self.text(ui, &tail(&self.last_expr, 40), t.font(15.0, false), p.muted);
                ui.add_space(4.0);

                // linha principal
                let main = if self.just_evaluated {
                    self.value.map(|v| format_number(v, true)).unwrap_or_default()
                } else if self.expr.is_empty() {
                    "0".to_string()
                } else {
                    self.expr.clone()
                };
                let len = main.chars().count() as f32;
                let size = (52.0 - (len - 9.0).max(0.0) * 2.4).clamp(24.0, 52.0);
                self.text(ui, &tail(&main, 26), t.font(size, true), p.text);

                // prévia / erro
                if let Some(err) = &self.error {
                    self.text(ui, err, t.font(15.0, false), p.danger);
                } else if !self.just_evaluated && self.expr.chars().any(|c| !c.is_ascii_digit() && c != ',') {
                    if let Ok(v) = evaluate(&self.expr, self.angle) {
                        self.text(ui, &format!("= {}", format_number(v, true)), t.font(17.0, false), p.accent);
                    }
                }
            });
        });
    }

    /// Botão da calculadora, desenhado à mão para cada tema.
    fn key_button(&self, ui: &mut egui::Ui, size: Vec2, label: &str, kind: Kind) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let p = self.theme.pal();
        let hovered = resp.hovered();
        let down = resp.is_pointer_button_down_on();
        let fs = (size.y * match kind {
            Kind::Num => 0.40,
            Kind::Op => 0.42,
            Kind::Func => 0.34,
            Kind::Eq => 0.44,
            Kind::Clear => 0.36,
            Kind::Mem { .. } => 0.0,
        })
        .clamp(15.0, 28.0);
        let fs = if matches!(kind, Kind::Mem { .. }) { 13.0 } else { fs };
        let (hovered, down) = match kind {
            Kind::Mem { enabled: false } => (false, false),
            _ => (hovered, down),
        };
        let painter = ui.painter();

        match self.theme {
            Theme::Moderno => {
                let (fill, color) = match kind {
                    Kind::Num => (p.num, p.text),
                    Kind::Op => (p.op, Color32::WHITE),
                    Kind::Func => (p.func, p.accent.gamma_multiply(1.15)),
                    Kind::Eq => (p.accent, Color32::WHITE),
                    Kind::Clear => (p.func, p.danger),
                    Kind::Mem { enabled } => (p.panel, if enabled { p.text } else { p.muted.gamma_multiply(0.45) }),
                };
                let r = if down {
                    rect.shrink(1.0)
                } else if hovered {
                    rect.expand(1.5)
                } else {
                    rect
                };
                let fill = if hovered { theme::mix(fill, Color32::WHITE, 0.06) } else { fill };
                painter.rect_filled(r, CornerRadius::same(14), fill);
                if hovered {
                    painter.rect_stroke(
                        r,
                        CornerRadius::same(14),
                        Stroke::new(1.0_f32, p.accent.gamma_multiply(0.7)),
                        egui::StrokeKind::Inside,
                    );
                }
                painter.text(r.center(), Align2::CENTER_CENTER, label, self.theme.font(fs, false), color);
            }
            Theme::Rpg => {
                let hex = |h: u32| Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8);
                let (top, bottom, color) = match kind {
                    Kind::Num => (hex(0x34489e), hex(0x111c55), p.text),
                    Kind::Op => (hex(0x4b3aa0), hex(0x1a1350), p.text),
                    Kind::Func => (hex(0x23336f), hex(0x0b1238), p.accent),
                    Kind::Eq => (hex(0xd9b155), hex(0x6e4c10), Color32::WHITE),
                    Kind::Clear => (hex(0x8a2a48), hex(0x2c0b1a), hex(0xffd6d6)),
                    Kind::Mem { enabled } => (
                        hex(0x1c2a68),
                        hex(0x0b1238),
                        if enabled { p.text } else { p.muted.gamma_multiply(0.45) },
                    ),
                };
                let (top, bottom) = if down {
                    (bottom, top)
                } else if hovered {
                    (theme::mix(top, Color32::WHITE, 0.15), theme::mix(bottom, Color32::WHITE, 0.08))
                } else {
                    (top, bottom)
                };
                painter.extend(theme::rpg_window(rect, top, bottom, hovered));
                let offset = if down { Vec2::new(1.0, 1.0) } else { Vec2::ZERO };
                // símbolos (− × ÷ ± ⌫ ...) ficam melhores na Segoe UI
                let symbol = !label.chars().all(|c| c.is_ascii_alphanumeric());
                let font = if symbol { FontId::proportional(fs) } else { self.theme.font(fs, false) };
                theme::shadow_text(painter, rect.center() + offset, Align2::CENTER_CENTER, label, font, color);
                if hovered {
                    // cursor de seleção
                    theme::shadow_text(
                        painter,
                        rect.left_center() + Vec2::new(7.0, 0.0),
                        Align2::LEFT_CENTER,
                        "▶",
                        self.theme.font((fs * 0.5).max(10.0), false),
                        p.accent,
                    );
                }
            }
        }
        resp
    }

    fn buttons(&mut self, ui: &mut egui::Ui) {
        let rows: Vec<&[Btn]> = if self.scientific {
            SCI_ROWS.iter().chain(STD_ROWS.iter()).copied().collect()
        } else {
            STD_ROWS.to_vec()
        };
        let gap = 8.0;
        let mut pressed: Option<&str> = None;
        let mut mem_pressed: Option<&str> = None;

        // fileira da memória
        let mw = (ui.available_width() - gap * (MEM_KEYS.len() as f32 - 1.0)) / MEM_KEYS.len() as f32;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for &(label, tip) in MEM_KEYS {
                let enabled = self.memory.is_some() || !matches!(label, "MC" | "MR");
                let resp = self.key_button(ui, Vec2::new(mw, MEM_H), label, Kind::Mem { enabled }).on_hover_text(tip);
                if resp.clicked() && enabled {
                    mem_pressed = Some(label);
                }
                if resp.has_focus() {
                    resp.surrender_focus();
                }
            }
        });
        ui.add_space(gap - ui.spacing().item_spacing.y);

        let n = rows.len() as f32;
        let h = ((ui.available_height() - gap * (n - 1.0)) / n).clamp(36.0, 90.0);

        for row in &rows {
            let cols = row.len() as f32;
            let w = (ui.available_width() - gap * (cols - 1.0)) / cols;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for &(label, key, kind) in row.iter() {
                    let resp = self.key_button(ui, Vec2::new(w, h), label, kind);
                    if resp.clicked() {
                        pressed = Some(key);
                    }
                    if resp.has_focus() {
                        resp.surrender_focus(); // evita que Enter "clique" o botão de novo
                    }
                }
            });
            ui.add_space(gap - ui.spacing().item_spacing.y);
        }
        if let Some(k) = pressed {
            self.input(k);
        }
        if let Some(k) = mem_pressed {
            self.memory_input(k);
        }
    }

    fn history_panel(&mut self, ctx: &egui::Context) {
        let p = self.theme.pal();
        let t = self.theme;
        let fill = match t {
            Theme::Moderno => p.panel,
            Theme::Rpg => Color32::from_black_alpha(90),
        };
        egui::SidePanel::right("historico")
            .resizable(false)
            .exact_width(HIST_W - 16.0)
            .frame(egui::Frame::new().fill(fill).inner_margin(Margin::same(14)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    self.text(ui, "Histórico", t.font(18.0, false), p.text);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if !self.history.is_empty() && ui.small_button("Limpar").clicked() {
                            self.history.clear();
                        }
                    });
                });
                ui.add_space(8.0);
                if self.history.is_empty() {
                    ui.add_space(20.0);
                    ui.vertical_centered(|ui| {
                        self.text(ui, "Nada por aqui ainda", t.font(14.0, false), p.muted);
                    });
                    return;
                }
                let mut chosen = None;
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    for (idx, item) in self.history.iter().enumerate().rev() {
                        let resp = self
                            .panel(ui, 10, Margin::same(10), |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                ui.with_layout(Layout::top_down(Align::Max), |ui| {
                                    let expr = tail(&format!("{} =", item.expr), 26);
                                    self.text(ui, &expr, t.font(13.0, false), p.muted);
                                    let len = item.display.chars().count();
                                    let size = if len <= 14 { 20.0 } else { (20.0 - (len - 14) as f32).max(13.0) };
                                    self.text(ui, &tail(&item.display, 24), t.font(size, false), p.text);
                                });
                            })
                            .response
                            .interact(egui::Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if resp.clicked() {
                            chosen = Some(idx);
                        }
                        ui.add_space(6.0);
                    }
                });
                if let Some(idx) = chosen {
                    let item = &self.history[idx];
                    self.last_expr = format!("{} =", item.expr);
                    self.value = Some(item.value);
                    self.expr = raw(item.value);
                    self.just_evaluated = true;
                    self.error = None;
                }
            });
    }
}

/// Mantém só os últimos `max` caracteres (o fim da expressão é o que importa).
fn tail(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max {
        s.to_string()
    } else {
        format!("…{}", s.chars().skip(n - max + 1).collect::<String>())
    }
}

// ---------- salvar / carregar entre sessões ----------

impl App {
    fn load(&mut self, st: &dyn eframe::Storage) {
        let get = |k: &str| st.get_string(k);
        if let Some(v) = get("theme") {
            self.theme = if v == "moderno" { Theme::Moderno } else { Theme::Rpg };
        }
        if let Some(v) = get("scientific") {
            self.scientific = v == "1";
        }
        if let Some(v) = get("show_history") {
            self.show_history = v == "1";
        }
        if let Some(v) = get("angle") {
            self.angle = if v == "rad" { AngleMode::Rad } else { AngleMode::Deg };
        }
        if let Some(v) = get("sound") {
            self.sound = v == "1";
        }
        self.memory = get("memory").and_then(|v| v.parse().ok());
        if let Some(h) = get("history") {
            self.history = h
                .lines()
                .filter_map(|line| {
                    let (expr, val) = line.rsplit_once('\t')?;
                    let value: f64 = val.parse().ok()?;
                    Some(HistItem { expr: expr.to_string(), display: format_number(value, true), value })
                })
                .collect();
        }
    }
}

impl eframe::App for App {
    fn save(&mut self, st: &mut dyn eframe::Storage) {
        let b = |x: bool| if x { "1" } else { "0" }.to_string();
        st.set_string("theme", if self.theme == Theme::Moderno { "moderno" } else { "rpg" }.into());
        st.set_string("scientific", b(self.scientific));
        st.set_string("show_history", b(self.show_history));
        st.set_string("angle", if self.angle == AngleMode::Rad { "rad" } else { "deg" }.into());
        st.set_string("sound", b(self.sound));
        st.set_string("memory", self.memory.map(|m| m.to_string()).unwrap_or_default());
        let hist: Vec<String> = self
            .history
            .iter()
            .map(|h| format!("{}\t{}", h.expr.replace(['\t', '\n'], " "), h.value))
            .collect();
        st.set_string("history", hist.join("\n"));
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_keyboard(ctx);

        let bg = match self.theme {
            Theme::Moderno => self.theme.pal().bg,
            Theme::Rpg => {
                theme::rpg_background(&ctx.layer_painter(egui::LayerId::background()), ctx.screen_rect());
                Color32::TRANSPARENT
            }
        };

        if self.show_history {
            self.history_panel(ctx);
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(bg).inner_margin(Margin::same(14)))
            .show(ctx, |ui| {
                self.top_bar(ui);
                ui.add_space(10.0);
                self.display(ui);
                ui.add_space(12.0);
                self.buttons(ui);
            });
    }
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let defaults = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut load = |name: &str, file: &str| -> bool {
        match std::fs::read(format!("C:\\Windows\\Fonts\\{file}")) {
            Ok(bytes) => {
                fonts.font_data.insert(name.to_owned(), egui::FontData::from_owned(bytes).into());
                true
            }
            Err(_) => false,
        }
    };
    let has_ui = load("segoe", "segoeui.ttf");
    let has_light = load("segoe_light", "segoeuisl.ttf");
    let has_sym = load("segoe_sym", "seguisym.ttf");
    let has_rpg = load("rpg", "bahnschrift.ttf");

    let mut prop = Vec::new();
    if has_ui {
        prop.push("segoe".to_owned());
    }
    if has_sym {
        prop.push("segoe_sym".to_owned());
    }
    prop.extend(defaults);

    let with_first = |first: &str, has: bool| {
        let mut v = Vec::new();
        if has {
            v.push(first.to_owned());
        }
        v.extend(prop.iter().cloned());
        v
    };
    let light = with_first("segoe_light", has_light);
    let rpg = with_first("rpg", has_rpg);

    fonts.families.insert(FontFamily::Proportional, prop);
    fonts.families.insert(FontFamily::Name("light".into()), light);
    fonts.families.insert(FontFamily::Name("rpg".into()), rpg);
    ctx.set_fonts(fonts);
}

fn apply_style(ctx: &egui::Context, theme: Theme) {
    let p = theme.pal();
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.panel_fill = p.bg;
    style.visuals.window_fill = p.bg;
    let w = &mut style.visuals.widgets;
    w.inactive.bg_stroke = Stroke::NONE;
    w.inactive.weak_bg_fill = p.func;
    w.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent.gamma_multiply(0.7));
    w.hovered.expansion = 1.5;
    w.active.bg_stroke = Stroke::new(1.5_f32, p.accent);
    w.active.expansion = -1.0;
    match theme {
        Theme::Moderno => {
            style.visuals.selection.bg_fill = p.accent;
            style.visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
            style.override_font_id = None;
        }
        Theme::Rpg => {
            style.visuals.selection.bg_fill = theme::WIN_TOP;
            style.visuals.selection.stroke = Stroke::new(1.0_f32, p.accent);
            style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, theme::BORDER.gamma_multiply(0.3));
        }
    }
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(10.0, 5.0);
    ctx.set_theme(egui::Theme::Dark);
    ctx.set_style_of(egui::Theme::Dark, style);
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Calculadora")
            .with_inner_size([BASE_W, STD_H])
            .with_min_inner_size([300.0, 480.0])
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
                    .expect("ícone inválido"),
            ),
        ..Default::default()
    };
    eframe::run_native(
        "Calculadora",
        options,
        Box::new(|cc| {
            let mut app = App::default();
            if let Some(st) = cc.storage {
                app.load(st);
            }
            setup_fonts(&cc.egui_ctx);
            apply_style(&cc.egui_ctx, app.theme);
            app.resize(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod app_tests {
    use super::*;

    fn run(keys: &[&str]) -> App {
        let mut a = App::default();
        for k in keys {
            a.press(k);
        }
        a
    }

    #[test]
    fn novo_numero_apos_igual() {
        let a = run(&["2", "^", "1", "0", "=", "sin(", "3", "0", ")", "="]);
        assert_eq!(a.history[0].display, "1.024");
        assert_eq!(a.history[1].expr, "sin(30)");
        assert_eq!(a.expr, "0,5");
    }

    #[test]
    fn continua_com_operador_apos_igual() {
        let a = run(&["5", "=", "+", "1", "="]);
        assert_eq!(a.history[1].expr, "5+1");
    }

    #[test]
    fn troca_operador_e_negativo() {
        assert_eq!(run(&["5", "+", "×", "2"]).expr, "5×2");
        assert_eq!(run(&["5", "×", "−", "2"]).expr, "5×−2");
        assert_eq!(run(&["5", "×", "−", "+"]).expr, "5+");
        assert_eq!(run(&["1", "2", "±"]).expr, "−12");
        assert_eq!(run(&["1", "2", "±", "±"]).expr, "12");
        assert_eq!(run(&["3", "−", "4", "±"]).expr, "3−−4");
    }

    #[test]
    fn virgula_e_apagar() {
        assert_eq!(run(&[",", "5"]).expr, "0,5");
        assert_eq!(run(&["1", ",", "2", ","]).expr, "1,2");
        assert_eq!(run(&["2", "sin(", "⌫"]).expr, "2");
        assert!(run(&["1", "÷", "0", "="]).error.is_some());
    }
}

#[cfg(test)]
mod memoria_tests {
    use super::*;

    fn app() -> App {
        App { sound: false, ..App::default() }
    }

    #[test]
    fn ms_mr_mais_menos() {
        let mut a = app();
        for k in ["1", "0", "+", "5"] {
            a.press(k);
        }
        a.memory_op("MS"); // avalia 10+5
        assert_eq!(a.memory, Some(15.0));
        a.press("2");
        a.memory_op("M+");
        assert_eq!(a.memory, Some(17.0));
        a.press("7");
        a.memory_op("M−");
        assert_eq!(a.memory, Some(10.0));
        a.press("C");
        a.press("3");
        a.press("×");
        a.memory_op("MR");
        assert_eq!(a.expr, "3×10");
        a.press("=");
        assert_eq!(a.value, Some(30.0));
        a.memory_op("MC");
        assert_eq!(a.memory, None);
    }

    #[test]
    fn mr_substitui_numero_digitado() {
        let mut a = app();
        a.memory = Some(-4.0);
        for k in ["2", "+", "9", "9"] {
            a.press(k);
        }
        a.memory_op("MR");
        assert_eq!(a.expr, "2+−4");
        a.press("=");
        assert_eq!(a.value, Some(-2.0));
        assert_eq!(a.expr, "−2"); // resultado negativo usa o sinal de menos da calculadora
    }

    #[test]
    fn colar() {
        let mut a = app();
        a.paste("sin(30)*1.234,5");
        assert_eq!(a.expr, "sin(30)×1234,5");
        let mut b = app();
        b.paste("sqrt(16) + 2.5");
        assert_eq!(b.expr, "√(16)+2,5");
        b.press("=");
        assert_eq!(b.value, Some(6.5));
        assert_eq!(b.copy_text(), "6,5");
    }
}
