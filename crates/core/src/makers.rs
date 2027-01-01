//! Who makes a model or sells a plan, and the sign they are known by.
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Debug)]
pub struct Maker {
    pub id: &'static str,
    pub name: &'static str,
    /// How the names of their models begin.
    models: &'static [&'static str],
    /// How others call them where a plan is theirs.
    plans: &'static [&'static str],
}
const fn maker(id: &'static str, name: &'static str, models: &'static [&'static str], plans: &'static [&'static str]) -> Maker {
    Maker { id, name, models, plans }
}
static ALL: [Maker; 20] = [
    maker("anthropic", "Anthropic", &["claude"], &["claude"]),
    maker("openai", "OpenAI", &["gpt", "chatgpt", "codex", "o1", "o3", "o4"], &["codex"]),
    maker("google", "Google", &["gemini", "gemma"], &["gemini"]),
    maker("antigravity", "Antigravity", &[], &[]),
    maker("fireworks", "Fireworks", &[], &[]),
    maker("commandcode", "CommandCode", &[], &["command-code"]),
    maker("deepseek", "DeepSeek", &["deepseek"], &[]),
    maker("xai", "xAI", &["grok"], &["grok"]),
    maker("mistral", "Mistral", &["mistral", "mixtral", "ministral", "magistral", "devstral", "codestral"], &[]),
    maker("qwen", "Qwen", &["qwen", "qwq"], &["alibaba"]),
    maker("moonshot", "Moonshot", &["kimi", "moonshot"], &["kimi"]),
    maker("zai", "Z.ai", &["glm"], &["glm", "zhipu"]),
    maker("minimax", "MiniMax", &["minimax"], &[]),
    maker("meta", "Meta", &["llama"], &[]),
    maker("xiaomi", "Xiaomi", &["mimo"], &["mimo"]),
    maker("cohere", "Cohere", &["command"], &[]),
    maker("nvidia", "NVIDIA", &["nemotron"], &[]),
    maker("stepfun", "StepFun", &["step"], &[]),
    maker("copilot", "GitHub Copilot", &[], &["github"]),
    maker("openrouter", "OpenRouter", &[], &[]),
];

/// The first word of `name`, and whether it begins with `start`. A version may stand right behind it: `qwen3`.
fn begins(name: &str, start: &str) -> bool {
    name.strip_prefix(start).is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphabetic()))
}
impl Maker {
    /// Of a model, by its name: `claude-opus-5-6`, `openai/gpt-oss-120b`, `us.anthropic.claude-sonnet-5`.
    pub fn of_model(model: &str) -> Option<&'static Maker> {
        let model = model.to_lowercase();
        // What is behind the last stroke is the model, and before it is who offers it, which may be somebody else.
        let name = model.rsplit('/').next()?;
        // Clouds put where it runs and who makes it in front, with a dot. Versions have dots as well.
        let mut parts = std::iter::once(name).chain(name.match_indices('.').map(|(i, _)| &name[i + 1..]));
        parts.find_map(|n| ALL.iter().find(|m| m.models.iter().any(|s| begins(n, s))))
    }
    /// Of a plan or a program, by what it is called where it is from: `openai-codex`, `claude-code`.
    pub fn of_plan(id: &str) -> Option<&'static Maker> {
        let id = id.to_lowercase();
        ALL.iter().find(|m| begins(&id, m.id) || m.plans.iter().any(|s| begins(&id, s)))
    }
    /// The outlines of its sign, in a box of `BOX`: see `steps`.
    pub fn sign(&self) -> &'static str {
        static SIGNS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| include_str!("makers.txt").lines().filter_map(|l| l.split_once(' ')).collect());
        SIGNS.get(self.id).copied().unwrap_or_default()
    }
}

/// How wide and high the box of a sign is.
pub const BOX: f32 = 2400.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Move([f32; 2]),
    Line([f32; 2]),
    Curve([f32; 6]),
    Close,
}
/// What an outline is made of. Where two of its parts lie on each other is a hole.
pub fn steps(outline: &str) -> impl Iterator<Item = Step> + '_ {
    let starts = outline.match_indices(|c: char| c.is_ascii_alphabetic()).map(|(i, _)| i);
    let ends = starts.clone().skip(1).chain([outline.len()]);
    starts.zip(ends).filter_map(|(from, to)| {
        let mut n = outline[from + 1..to].split(' ').filter_map(|n| n.parse::<f32>().ok());
        let mut next = || n.next();
        Some(match outline.as_bytes()[from] {
            b'M' => Step::Move([next()?, next()?]),
            b'L' => Step::Line([next()?, next()?]),
            b'C' => Step::Curve([next()?, next()?, next()?, next()?, next()?, next()?]),
            _ => Step::Close,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whose_model_it_is() {
        let of = |m: &str| Maker::of_model(m).map_or("", |m| m.id);
        for (model, id) in [
            ("claude-opus-5-6", "anthropic"),
            ("anthropic/claude-sonnet-5", "anthropic"),
            ("us.anthropic.claude-sonnet-5-v1:0", "anthropic"),
            ("gpt-6.3-astra", "openai"),
            ("openai/gpt-oss-120b", "openai"),
            ("o3-mini", "openai"),
            ("Gemini-3.5-Pro", "google"),
            ("accounts/fireworks/models/deepseek-v4p1", "deepseek"),
            ("deepseek/deepseek-v4.1-flash", "deepseek"),
            ("qwen3-coder", "qwen"),
            ("kimi-k3", "moonshot"),
            ("glm-5", "zai"),
            ("grok-5", "xai"),
            ("command-r-plus", "cohere"),
        ] {
            assert_eq!(of(model), id, "{model}");
        }
        // Nobody is guessed at.
        for model in ["", "nous/hermes-5", "stepwise-1", "commander", "olmo-3", "metamath", "my-claude-like-model", "/"] {
            assert_eq!(of(model), "", "{model}");
        }
    }
    #[test]
    fn whose_plan_it_is() {
        let of = |m: &str| Maker::of_plan(m).map_or("", |m| m.id);
        for (plan, id) in [("anthropic", "anthropic"), ("openai-codex", "openai"), ("claude-code", "anthropic"), ("codex", "openai"), ("fireworks", "fireworks"), ("commandcode", "commandcode"), ("antigravity", "antigravity"), ("github-copilot", "copilot"), ("Antigravity", "antigravity")] {
            assert_eq!(of(plan), id, "{plan}");
        }
        assert_eq!([of(""), of("hermes"), of("metal")], [""; 3]);
    }
    #[test]
    fn every_sign_can_be_drawn() {
        for m in &ALL {
            assert!(!m.sign().is_empty(), "{}", m.id);
            for outline in m.sign().split('|') {
                let all: Vec<_> = steps(outline).collect();
                // None is left out because it could not be read.
                assert_eq!(all.len(), outline.matches(|c: char| c.is_ascii_alphabetic()).count(), "{}", m.id);
                assert!(matches!(all[0], Step::Move(_)), "{}", m.id);
                // A curve may be pulled from outside, but ends inside.
                let inside = |n: &[f32]| n.iter().all(|n| (-60.0..=BOX + 60.0).contains(n));
                assert!(all.iter().all(|s| match s { Step::Move(n) | Step::Line(n) => inside(n), Step::Curve(n) => inside(&n[4..]), Step::Close => true }), "{}", m.id);
            }
        }
        assert_eq!(include_str!("makers.txt").lines().count(), ALL.len(), "no sign that nobody uses");
        assert_eq!(steps("M1 2L3 4C1 2 3 4 5 -6Z").collect::<Vec<_>>(), [Step::Move([1.0, 2.0]), Step::Line([3.0, 4.0]), Step::Curve([1.0, 2.0, 3.0, 4.0, 5.0, -6.0]), Step::Close]);
    }
}
