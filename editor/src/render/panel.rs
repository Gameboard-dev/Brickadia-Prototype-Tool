//! The egui panel's input, apart from its painting: the events of a frame
//! given to egui, and what egui then draws, as triangles for a renderer to
//! paint (`gl.rs` with `egui_glow`, the Vulkan renderer with its own pass).
//!
//! three-d's `GUI` does both, and paints with `egui_glow`, which needs an
//! OpenGL context. The input half is three-d 0.19's `GUI::update`
//! (`gui/egui_gui.rs`, MIT licence, Copyright (c) 2019 Asger Nyman
//! Christiansen), kept as it is so that the panel answers the mouse and
//! the keys under both renderers exactly as it did.
//! https://github.com/asny/three-d/blob/0.19.0/src/gui/egui_gui.rs

use three_d::{egui, Event, Modifiers, Viewport};

/// What egui drew in a frame: its triangles, the textures it changed, and
/// its points to a pixel, for a renderer to paint over the view.
pub struct Painted {
    pub primitives: Vec<egui::ClippedPrimitive>,
    pub textures: egui::TexturesDelta,
    pub pixels_per_point: f32,
    /// the size it was laid out at, in pixels
    pub size: [u32; 2],
}

/// An egui context and what it needs between frames.
pub struct Panel {
    egui_context: egui::Context,
    output: Option<egui::FullOutput>,
    viewport: Viewport,
    modifiers: Modifiers,
}

impl Default for Panel {
    fn default() -> Panel {
        Panel { egui_context: egui::Context::default(), output: None, viewport: Viewport::new_at_origo(1, 1), modifiers: Modifiers::default() }
    }
}

impl Panel {
    pub fn context(&self) -> &egui::Context {
        &self.egui_context
    }

    /// Give egui the frame's events and lay the panel out with `callback`;
    /// events egui takes are marked handled. True if egui wants the pointer or the keys.
    pub fn update(&mut self, events: &mut [Event], accumulated_time_in_ms: f64, viewport: Viewport, device_pixel_ratio: f32, callback: impl FnMut(&mut egui::Ui)) -> bool {
        self.egui_context.set_pixels_per_point(device_pixel_ratio);
        self.viewport = viewport;
        let egui_input = egui::RawInput {
            screen_rect: Some(egui::Rect {
                min: egui::Pos2 {
                    x: viewport.x as f32 / device_pixel_ratio,
                    y: viewport.y as f32 / device_pixel_ratio,
                },
                max: egui::Pos2 {
                    x: viewport.x as f32 / device_pixel_ratio
                        + viewport.width as f32 / device_pixel_ratio,
                    y: viewport.y as f32 / device_pixel_ratio
                        + viewport.height as f32 / device_pixel_ratio,
                },
            }),
            time: Some(accumulated_time_in_ms * 0.001),
            modifiers: (&self.modifiers).into(),
            events: events
                .iter()
                .filter_map(|event| match event {
                    Event::KeyPress {
                        kind,
                        modifiers,
                        handled,
                    } => {
                        if !handled {
                            translate_key(kind).map(|key| egui::Event::Key {
                                key,
                                pressed: true,
                                modifiers: modifiers.into(),
                                repeat: false,
                                physical_key: None,
                            })
                        } else {
                            None
                        }
                    }
                    Event::KeyRelease {
                        kind,
                        modifiers,
                        handled,
                    } => {
                        if !handled {
                            translate_key(kind).map(|key| egui::Event::Key {
                                key,
                                pressed: false,
                                modifiers: modifiers.into(),
                                repeat: false,
                                physical_key: None,
                            })
                        } else {
                            None
                        }
                    }
                    Event::MousePress {
                        button,
                        position,
                        modifiers,
                        handled,
                    } => {
                        if !handled {
                            Some(egui::Event::PointerButton {
                                pos: egui::Pos2 {
                                    x: position.x / device_pixel_ratio,
                                    y: (viewport.height as f32 - position.y) / device_pixel_ratio,
                                },
                                button: button.into(),
                                pressed: true,
                                modifiers: modifiers.into(),
                            })
                        } else {
                            None
                        }
                    }
                    Event::MouseRelease {
                        button,
                        position,
                        modifiers,
                        handled,
                    } => {
                        if !handled {
                            Some(egui::Event::PointerButton {
                                pos: egui::Pos2 {
                                    x: position.x / device_pixel_ratio,
                                    y: (viewport.height as f32 - position.y) / device_pixel_ratio,
                                },
                                button: button.into(),
                                pressed: false,
                                modifiers: modifiers.into(),
                            })
                        } else {
                            None
                        }
                    }
                    Event::MouseMotion {
                        position, handled, ..
                    } => {
                        if !handled {
                            Some(egui::Event::PointerMoved(egui::Pos2 {
                                x: position.x / device_pixel_ratio,
                                y: (viewport.height as f32 - position.y) / device_pixel_ratio,
                            }))
                        } else {
                            None
                        }
                    }
                    Event::Text(text) => Some(egui::Event::Text(text.clone())),
                    Event::MouseLeave => Some(egui::Event::PointerGone),
                    Event::MouseWheel {
                        delta,
                        handled,
                        modifiers,
                        ..
                    } => {
                        if !handled {
                            Some(egui::Event::MouseWheel {
                                delta: egui::Vec2::new(delta.0, delta.1),
                                unit: egui::MouseWheelUnit::Point,
                                modifiers: modifiers.into(),
                                phase: egui::TouchPhase::Move,
                            })
                        } else {
                            None
                        }
                    }
                    Event::PinchGesture { delta, handled, .. } => {
                        if !handled {
                            Some(egui::Event::Zoom(delta.exp()))
                        } else {
                            None
                        }
                    }
                    _ => None,
                })
                .collect::<Vec<_>>(),
            ..Default::default()
        };

        let mut output = self.egui_context.run_ui(egui_input, callback);
        // A frame laid out and not painted (resting in the background, see
        // `rest`) is never taken: its shapes are passed over, but not its
        // textures' changes, a glyph added to the font's among them, which
        // egui gives once. They go before this frame's, in their order.
        if let Some(untaken) = self.output.take() {
            let mut textures = untaken.textures_delta;
            textures.append(std::mem::take(&mut output.textures_delta));
            output.textures_delta = textures;
        }
        self.output = Some(output);

        for event in events.iter_mut() {
            if let Event::ModifiersChange { modifiers } = event {
                self.modifiers = *modifiers;
            }
            if self.egui_context.egui_is_using_pointer() {
                match event {
                    Event::MousePress {
                        ref mut handled, ..
                    } => {
                        *handled = true;
                    }
                    Event::MouseRelease {
                        ref mut handled, ..
                    } => {
                        *handled = true;
                    }
                    Event::MouseWheel {
                        ref mut handled, ..
                    } => {
                        *handled = true;
                    }
                    Event::MouseMotion {
                        ref mut handled, ..
                    } => {
                        *handled = true;
                    }
                    Event::PinchGesture {
                        ref mut handled, ..
                    } => {
                        *handled = true;
                    }
                    Event::RotationGesture {
                        ref mut handled, ..
                    } => {
                        *handled = true;
                    }
                    _ => {}
                }
            }

            if self.egui_context.egui_wants_keyboard_input() {
                match event {
                    Event::KeyRelease {
                        ref mut handled, ..
                    } => {
                        *handled = true;
                    }
                    Event::KeyPress {
                        ref mut handled, ..
                    } => {
                        *handled = true;
                    }
                    _ => {}
                }
            }
        }
        self.egui_context.egui_wants_pointer_input()
            || self.egui_context.egui_wants_keyboard_input()
    }

    /// What was laid out by the last [`Panel::update`], as triangles; `None` if it has been taken.
    pub fn take(&mut self) -> Option<Painted> {
        let output = self.output.take()?;
        let pixels_per_point = self.egui_context.pixels_per_point();
        let primitives = self.egui_context.tessellate(output.shapes, pixels_per_point);
        Some(Painted { primitives, textures: output.textures_delta, pixels_per_point, size: [self.viewport.width, self.viewport.height] })
    }
}

fn translate_key(key: &three_d::Key) -> Option<egui::Key> {
    use crate::control::Key as InputKey;
    use egui::Key;

    Some(match key {
        InputKey::ArrowDown => Key::ArrowDown,
        InputKey::ArrowLeft => Key::ArrowLeft,
        InputKey::ArrowRight => Key::ArrowRight,
        InputKey::ArrowUp => Key::ArrowUp,
        InputKey::Escape => Key::Escape,
        InputKey::Tab => Key::Tab,
        InputKey::Backspace => Key::Backspace,
        InputKey::Enter => Key::Enter,
        InputKey::Space => Key::Space,
        InputKey::Insert => Key::Insert,
        InputKey::Delete => Key::Delete,
        InputKey::Home => Key::Home,
        InputKey::End => Key::End,
        InputKey::PageUp => Key::PageUp,
        InputKey::PageDown => Key::PageDown,
        InputKey::Copy => Key::Copy,
        InputKey::Paste => Key::Paste,
        InputKey::Cut => Key::Cut,
        InputKey::Num0 => Key::Num0,
        InputKey::Num1 => Key::Num1,
        InputKey::Num2 => Key::Num2,
        InputKey::Num3 => Key::Num3,
        InputKey::Num4 => Key::Num4,
        InputKey::Num5 => Key::Num5,
        InputKey::Num6 => Key::Num6,
        InputKey::Num7 => Key::Num7,
        InputKey::Num8 => Key::Num8,
        InputKey::Num9 => Key::Num9,
        InputKey::A => Key::A,
        InputKey::B => Key::B,
        InputKey::C => Key::C,
        InputKey::D => Key::D,
        InputKey::E => Key::E,
        InputKey::F => Key::F,
        InputKey::G => Key::G,
        InputKey::H => Key::H,
        InputKey::I => Key::I,
        InputKey::J => Key::J,
        InputKey::K => Key::K,
        InputKey::L => Key::L,
        InputKey::M => Key::M,
        InputKey::N => Key::N,
        InputKey::O => Key::O,
        InputKey::P => Key::P,
        InputKey::Q => Key::Q,
        InputKey::R => Key::R,
        InputKey::S => Key::S,
        InputKey::T => Key::T,
        InputKey::U => Key::U,
        InputKey::V => Key::V,
        InputKey::W => Key::W,
        InputKey::X => Key::X,
        InputKey::Y => Key::Y,
        InputKey::Z => Key::Z,
        InputKey::F1 => Key::F1,
        InputKey::F2 => Key::F2,
        InputKey::F3 => Key::F3,
        InputKey::F4 => Key::F4,
        InputKey::F5 => Key::F5,
        InputKey::F6 => Key::F6,
        InputKey::F7 => Key::F7,
        InputKey::F8 => Key::F8,
        InputKey::F9 => Key::F9,
        InputKey::F10 => Key::F10,
        InputKey::F11 => Key::F11,
        InputKey::F12 => Key::F12,
        InputKey::F13 => Key::F13,
        InputKey::F14 => Key::F14,
        InputKey::F15 => Key::F15,
        InputKey::F16 => Key::F16,
        InputKey::F17 => Key::F17,
        InputKey::F18 => Key::F18,
        InputKey::F19 => Key::F19,
        InputKey::F20 => Key::F20,
        InputKey::F21 => Key::F21,
        InputKey::F22 => Key::F22,
        InputKey::F23 => Key::F23,
        InputKey::F24 => Key::F24,
        InputKey::Apostrophe => Key::Quote,
        InputKey::Backslash => Key::Backslash,
        InputKey::Colon => Key::Colon,
        InputKey::Comma => Key::Comma,
        InputKey::Equals => Key::Equals,
        InputKey::Grave => Key::Backtick,
        InputKey::LBracket => Key::OpenBracket,
        InputKey::Minus => Key::Minus,
        InputKey::Period => Key::Period,
        InputKey::Plus => Key::Plus,
        InputKey::RBracket => Key::CloseBracket,
        InputKey::Semicolon => Key::Semicolon,
        InputKey::Slash => Key::Slash,
        _ => return None,
    })
}

