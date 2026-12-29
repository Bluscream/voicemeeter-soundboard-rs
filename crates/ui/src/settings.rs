//! The form for the settings that both apps have.

use eframe::egui::{Checkbox, ComboBox, DragValue, Grid, Slider, TextEdit, Ui};
use macro_deck_core::{BackendKind, DeckSettings, LocalSettings, OutputSettings, VbanSettings};

const DEFAULT_PER_PAGE: usize = 40;

/// Shows the form. `devices` are the audio outputs to choose from.
pub(crate) fn form(ui: &mut Ui, settings: &mut DeckSettings, devices: &[String]) {
    ui.heading("Layout");
    let layout = &mut settings.layout;
    let mut paged = layout.per_page.is_some();
    if ui.checkbox(&mut paged, "Split into pages").changed() {
        layout.per_page = paged.then_some(DEFAULT_PER_PAGE);
    }
    Grid::new("layout").num_columns(2).show(ui, |ui| {
        if let Some(per_page) = &mut layout.per_page {
            ui.label("Buttons per page");
            ui.add(DragValue::new(per_page).range(1..=500));
            ui.end_row();
        }
        ui.label("Gap between buttons");
        ui.add(Slider::new(&mut layout.gap, 0.0..=40.0).step_by(1.0));
        ui.end_row();
        ui.label("Button rounding");
        percent(ui, &mut layout.rounding, 1.0);
        ui.end_row();
    });
    ui.checkbox(&mut settings.always_on_top, "Always on top");
    #[cfg(feature = "gpu")]
    {
        ui.checkbox(&mut settings.gpu, "Draw with the graphics card");
        ui.weak(
            "Changes at the next start. Needs far more memory; try it if the picture has errors.",
        );
    }

    ui.separator();
    ui.heading("Sound output");
    let output = &mut settings.output;
    ComboBox::from_id_salt("backend")
        .width(260.0)
        .selected_text(output.kind.name())
        .show_ui(ui, |ui| {
            for kind in BackendKind::ALL {
                ui.selectable_value(&mut output.kind, kind, kind.name());
            }
        });
    stop_others(ui, output);
    match output.kind {
        BackendKind::Voicemeeter => {
            ui.weak(
                "Plays through Voicemeeter's recorder, like MacroButtons. \
                 Set its volume and routing in Voicemeeter.",
            );
        }
        BackendKind::Vban => vban(ui, &mut output.vban),
        BackendKind::Local => local(ui, &mut output.local, devices),
    }
}

fn stop_others(ui: &mut Ui, output: &mut OutputSettings) {
    const LABEL: &str = "Stop other sounds when playing a new one";
    if matches!(output.kind, BackendKind::Voicemeeter | BackendKind::Vban) {
        // Shown but fixed; the user's choice for the other outputs is kept.
        ui.add_enabled(false, Checkbox::new(&mut true, LABEL))
            .on_disabled_hover_text("Voicemeeter's recorder can only play one sound at a time.");
        ui.weak("Always on here: Voicemeeter's recorder plays one sound at a time. To overlap sounds, use the built-in player and send to a Voicemeeter input.");
    } else {
        ui.checkbox(&mut output.stop_others, LABEL);
    }
}

fn vban(ui: &mut Ui, vban: &mut VbanSettings) {
    ui.weak(
        "Voicemeeter's recorder on the other PC plays the file, so that PC needs the same \
         sounds. Turn on VBAN there, with an incoming text stream of this name.",
    );
    Grid::new("vban").num_columns(2).show(ui, |ui| {
        ui.label("Address");
        ui.text_edit_singleline(&mut vban.host);
        ui.end_row();
        ui.label("Port");
        ui.add(DragValue::new(&mut vban.port));
        ui.end_row();
        ui.label("Stream name");
        ui.add(TextEdit::singleline(&mut vban.stream).char_limit(16));
        ui.end_row();
        ui.label("Sound folder here");
        ui.text_edit_singleline(&mut vban.local_folder);
        ui.end_row();
        ui.label("Same folder on that PC");
        ui.text_edit_singleline(&mut vban.remote_folder);
        ui.end_row();
    });
}

fn local(ui: &mut Ui, local: &mut LocalSettings, devices: &[String]) {
    ui.weak("Send to a virtual cable and choose that cable as the microphone in your call.");
    Grid::new("local").num_columns(2).show(ui, |ui| {
        ui.label("Send to");
        device(ui, "send", &mut local.send_device, "Nobody", devices);
        ui.end_row();
        ui.label("Send volume");
        percent(ui, &mut local.send_volume, 1.5);
        ui.end_row();
        ui.label("Listen on");
        device(
            ui,
            "listen",
            &mut local.listen_device,
            "System default",
            devices,
        );
        ui.end_row();
        ui.label("Listen volume");
        percent(ui, &mut local.listen_volume, 1.5);
        ui.end_row();
    });
}

fn device(ui: &mut Ui, id: &str, chosen: &mut String, none: &str, devices: &[String]) {
    let text = if chosen.is_empty() {
        none
    } else {
        chosen.as_str()
    }
    .to_owned();
    ComboBox::from_id_salt(id)
        .width(260.0)
        .selected_text(text)
        .show_ui(ui, |ui| {
            ui.selectable_value(chosen, String::new(), none);
            for name in devices {
                ui.selectable_value(chosen, name.clone(), name);
            }
        });
}

/// A slider that shows a fraction as a percentage, also when a number is typed in.
fn percent(ui: &mut Ui, value: &mut f32, max: f32) {
    ui.add(
        Slider::new(value, 0.0..=max)
            .step_by(0.01)
            .custom_formatter(|v, _| format!("{:.0} %", v * 100.0))
            .custom_parser(|text| {
                let number = text.trim().trim_end_matches('%').trim();
                number.parse::<f64>().ok().map(|v| v / 100.0)
            }),
    );
}
