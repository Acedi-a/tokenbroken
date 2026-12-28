use super::{drawing, fill_choice};
use crate::usage::{self, Agent, Filters, ProjectFilter, Record};
use fltk::{
    image::{PngImage, RgbImage, SvgImage},
    menu::Choice,
    prelude::*,
};
use std::collections::HashMap;

pub(super) const ALL_PROVIDERS: &str = "Todos los proveedores";
const ICON_SIZE: i32 = 16;
const ALL_AGENTS: &str = "Todos los agentes";

pub(super) fn add_agent_choices(choice: &mut Choice, icons: &drawing::Icons) {
    choice.add_choice(ALL_AGENTS);
    for agent in usage::Agent::ALL {
        choice.add_choice(&format!("  {}", agent.label()));
    }
    let mut images = usage::Agent::ALL.map(|agent| {
        icons
            .image(agent)
            .and_then(|image| image.copy_sized(ICON_SIZE, ICON_SIZE).to_rgb().ok())
            .or_else(|| svg(include_str!("../../assets/providers/generic.svg")))
    });
    for (index, image) in images.iter().enumerate() {
        if let Some(mut item) = choice.at(index as i32 + 1) {
            item.add_image(image.clone(), true);
        }
    }
    choice.draw(move |choice| {
        let index = choice_index(choice.value());
        let label = index
            .and_then(|i| usage::Agent::ALL.get(i))
            .map_or(ALL_AGENTS, |agent| agent.label());
        let icon = index
            .and_then(|i| images.get_mut(i))
            .and_then(Option::as_mut);
        drawing::selector_with_icon(choice, label, icon);
    });
}

pub(super) fn reload_agents(choice: &mut Choice, records: &[Record], filters: &mut Filters) {
    let available = usage::project_agents(records, &filters.project);
    let mut selected = 0;
    for (index, agent) in Agent::ALL.into_iter().enumerate() {
        let index = index as i32 + 1;
        if let Some(mut item) = choice.at(index) {
            if available.contains(&agent) {
                item.show();
                if filters.agent == Some(agent) {
                    selected = index;
                }
            } else {
                item.hide();
            }
        }
    }
    if selected == 0 {
        filters.agent = None;
    }
    choice.set_value(selected);
    choice.redraw();
}

fn choice_index(index: i32) -> Option<usize> {
    usize::try_from(index - 1).ok()
}

pub(super) struct ProviderMenu {
    keys: Vec<String>,
    images: HashMap<String, RgbImage>,
    fallback: Option<RgbImage>,
}

impl ProviderMenu {
    pub(super) fn new() -> Self {
        Self {
            keys: Vec::new(),
            images: HashMap::new(),
            fallback: svg(include_str!("../../assets/providers/generic.svg")),
        }
    }

    pub(super) fn selected(&self, index: i32) -> Option<&str> {
        choice_index(index)
            .and_then(|index| self.keys.get(index))
            .map(String::as_str)
    }

    pub(super) fn draw(&mut self, choice: &mut Choice) {
        let index = choice_index(choice.value());
        let selected = index.and_then(|index| self.keys.get(index));
        let label = selected.map_or(ALL_PROVIDERS, |key| usage::provider_label(key));
        let icon = selected.and_then(|key| self.images.get_mut(key).or(self.fallback.as_mut()));
        drawing::selector_with_icon(choice, label, icon);
    }

    pub(super) fn reload(
        &mut self,
        choice: &mut Choice,
        records: &[Record],
        filters: &mut Filters,
    ) {
        let all = usage::providers(records, &ProjectFilter::All, None);
        let mut added = false;
        for key in all {
            if self.keys.contains(&key) {
                continue;
            }
            if let Some(image) = provider_icon(&key) {
                self.images.insert(key.clone(), image);
            }
            self.keys.push(key);
            added = true;
        }

        // FLTK stores an image with each native entry. Keep the entries when the agent changes.
        if added {
            self.keys.sort_by_key(|key| usage::provider_sort_key(key));
            fill_choice(choice, ALL_PROVIDERS, &self.keys, |key| {
                format!("  {}", usage::provider_label(key))
            });
            for (index, key) in self.keys.iter().enumerate() {
                if let Some(mut item) = choice.at(index as i32 + 1) {
                    item.add_image(
                        self.images.get(key).or(self.fallback.as_ref()).cloned(),
                        true,
                    );
                }
            }
        }

        let available = usage::providers(records, &filters.project, filters.agent);
        let mut selected = 0;
        for (index, key) in self.keys.iter().enumerate() {
            let visible = available.contains(key);
            if let Some(mut item) = choice.at(index as i32 + 1) {
                if visible {
                    item.show();
                } else {
                    item.hide();
                }
            }
            if visible && filters.provider.as_ref() == Some(key) {
                selected = index as i32 + 1;
            }
        }
        if selected == 0 {
            filters.provider = None;
        }
        choice.set_value(selected);
        choice.redraw();
    }
}

fn provider_icon(key: &str) -> Option<RgbImage> {
    provider_logo(key, ICON_SIZE)
}

pub(super) fn provider_logo(key: &str, size: i32) -> Option<RgbImage> {
    let source = match key {
        "generic" => include_str!("../../assets/providers/generic.svg"),
        "anthropic" => include_str!("../../assets/providers/anthropic.svg"),
        "antigravity-acp" => include_str!("../../assets/providers/antigravity-color.svg"),
        "baidu" => include_str!("../../assets/providers/baidu-color.svg"),
        "deepseek" => include_str!("../../assets/providers/deepseek-color.svg"),
        "github-copilot" => include_str!("../../assets/providers/githubcopilot.svg"),
        "google" => include_str!("../../assets/providers/google-color.svg"),
        "lmstudio" => include_str!("../../assets/providers/lmstudio.svg"),
        "meta" => include_str!("../../assets/providers/meta-color.svg"),
        "minimax" => include_str!("../../assets/providers/minimax-color.svg"),
        "moonshotai" => include_str!("../../assets/providers/moonshot.svg"),
        "nvidia" => include_str!("../../assets/providers/nvidia-color.svg"),
        "openai" => include_str!("../../assets/providers/openai.svg"),
        "openrouter" => include_str!("../../assets/providers/openrouter-color.svg"),
        "poolside" => include_str!("../../assets/providers/poolside-color.svg"),
        "qwen" => include_str!("../../assets/providers/qwen-color.svg"),
        "xiaomi" => include_str!("../../assets/providers/xiaomimimo.svg"),
        "z-ai" => include_str!("../../assets/providers/zai.svg"),
        "opencode" => {
            let image = PngImage::from_data(include_bytes!("../../assets/opencode.png")).ok()?;
            return image.copy_sized(size, size).to_rgb().ok();
        }
        _ => return None,
    };
    sized_svg(source, size)
}

fn svg(source: &str) -> Option<RgbImage> {
    sized_svg(source, ICON_SIZE)
}

fn sized_svg(source: &str, size: i32) -> Option<RgbImage> {
    let mut svg = SvgImage::from_data(&source.replace("currentColor", "#eaf2ef")).ok()?;
    svg.scale(size, size, true, true);
    svg.normalize();
    svg.to_rgb().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::{Agent, Tokens};

    #[test]
    fn provider_menu_keeps_its_selection_indices_after_filtering_agents() {
        let _app = fltk::app::App::default();
        let mut control = Choice::default();
        control.add_choice(ALL_PROVIDERS);
        let mut menu = ProviderMenu::new();
        let mut filters = Filters::default();
        let records = [
            Record::new(
                Agent::Antigravity,
                0,
                "a",
                "gemini-3.8-flash",
                "a".into(),
                Tokens::default(),
            ),
            Record::new(
                Agent::Codex,
                0,
                "b",
                "gpt-6.1-sol",
                "b".into(),
                Tokens::default(),
            ),
        ];

        menu.reload(&mut control, &records, &mut filters);
        control.set_value(2);
        assert_eq!(menu.selected(control.value()), Some("openai"));
        assert!(menu.images.contains_key("openai"));

        filters.provider = Some("openai".into());
        filters.agent = Some(Agent::Antigravity);
        menu.reload(&mut control, &records, &mut filters);
        assert!(!control.at(2).unwrap().visible());
        assert_eq!(control.value(), 0);
        assert_eq!(filters.provider, None);
        control.set_value(1);
        assert_eq!(menu.selected(control.value()), Some("google"));
        assert!(menu.images.contains_key("google"));
    }
}
