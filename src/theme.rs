//! Temas visuais: "Moderno" (escuro/roxo) e "RPG" (menus clássicos de JRPG).

use eframe::egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke,
    StrokeKind, Vec2,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Theme {
    Moderno,
    Rpg,
}

pub struct Pal {
    pub bg: Color32,
    pub panel: Color32,
    pub num: Color32,
    pub func: Color32,
    pub op: Color32,
    pub accent: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub danger: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const MODERNO: Pal = Pal {
    bg: rgb(0x13131b),
    panel: rgb(0x1c1c28),
    num: rgb(0x2a2a3b),
    func: rgb(0x21212f),
    op: rgb(0x352b66),
    accent: rgb(0x8b6cff),
    text: rgb(0xeeeef6),
    muted: rgb(0x8888a2),
    danger: rgb(0xff6b81),
};

const RPG: Pal = Pal {
    bg: rgb(0x070b22),
    panel: rgb(0x0d1640),
    num: rgb(0x2c3f94),
    func: rgb(0x1c2a68),
    op: rgb(0x3d2f8c),
    accent: rgb(0xf2d27a),
    text: rgb(0xf5f6ff),
    muted: rgb(0xaab6e0),
    danger: rgb(0xffa0a0),
};

// Janelas no estilo RPG
pub const WIN_TOP: Color32 = rgb(0x3a51ad);
pub const WIN_BOTTOM: Color32 = rgb(0x0f1850);
pub const BORDER: Color32 = rgb(0xdfe5f5);

impl Theme {
    pub fn pal(self) -> &'static Pal {
        match self {
            Theme::Moderno => &MODERNO,
            Theme::Rpg => &RPG,
        }
    }

    /// Família de fonte; `big` é para o número principal do display.
    pub fn family(self, big: bool) -> FontFamily {
        match self {
            Theme::Rpg => FontFamily::Name("rpg".into()),
            Theme::Moderno if big => FontFamily::Name("light".into()),
            Theme::Moderno => FontFamily::Proportional,
        }
    }

    pub fn font(self, size: f32, big: bool) -> FontId {
        FontId::new(size, self.family(big))
    }

    pub fn toggled(self) -> Self {
        match self {
            Theme::Moderno => Theme::Rpg,
            Theme::Rpg => Theme::Moderno,
        }
    }
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

/// Retângulo com degradê vertical.
pub fn gradient(rect: Rect, top: Color32, bottom: Color32) -> Shape {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    Shape::mesh(mesh)
}

/// Janela de RPG: degradê azul, contorno escuro e borda prateada.
pub fn rpg_window(rect: Rect, top: Color32, bottom: Color32, highlight: bool) -> Vec<Shape> {
    let r = CornerRadius::same(3);
    let border = if highlight { Color32::WHITE } else { BORDER.gamma_multiply(0.85) };
    vec![
        gradient(rect, top, bottom),
        // reflexo sutil na parte de cima
        gradient(
            Rect::from_min_size(rect.min, Vec2::new(rect.width(), rect.height() * 0.45)),
            Color32::from_white_alpha(22),
            Color32::from_white_alpha(0),
        ),
        Shape::rect_stroke(rect, r, Stroke::new(1.5_f32, Color32::BLACK), StrokeKind::Outside),
        Shape::rect_stroke(rect, r, Stroke::new(if highlight { 2.0_f32 } else { 1.5 }, border), StrokeKind::Inside),
    ]
}

/// Texto com sombra (desenhado direto no painter).
pub fn shadow_text(painter: &Painter, pos: Pos2, anchor: Align2, text: &str, font: FontId, color: Color32) {
    painter.text(pos + Vec2::new(2.0, 2.0), anchor, text, font.clone(), Color32::from_black_alpha(210));
    painter.text(pos, anchor, text, font, color);
}

/// Fundo noturno com estrelas (posições fixas, pseudoaleatórias).
pub fn rpg_background(painter: &Painter, rect: Rect) {
    painter.add(gradient(rect, rgb(0x0b1440), rgb(0x010208)));
    let mut s: u32 = 0x9e37_79b9;
    let mut next = || {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (s >> 8) as f32 / 16_777_216.0
    };
    for _ in 0..110 {
        let (x, y, b) = (next(), next(), next());
        let pos = rect.min + Vec2::new(x * rect.width(), y * rect.height());
        painter.circle_filled(pos, 0.5 + b * 1.0, Color32::from_white_alpha((40.0 + b * 170.0) as u8));
    }
}
