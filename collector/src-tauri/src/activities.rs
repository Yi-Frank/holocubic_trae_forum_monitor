use crate::config::{ActivityOverride, Config};
use crate::normalize::{
    ACTIVITY_LIST_MAX, Activities, ActivityItem, ActivityStats, ActivityStatus, MONTHLY_MAX,
    MonthCount, TITLE_MAX_CHARS, clean_title, topic_url, truncate_chars,
};
use crate::sources::forum_public::RawTopic;
use chrono::{DateTime, Datelike, Duration, NaiveDate};
use regex::Regex;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;

pub const END_KEYWORDS: &[&str] = &[
    "已结束",
    "已开奖",
    "已发奖",
    "已截止",
    "活动结束",
    "活动回顾",
    "获奖公示",
    "获奖名单",
    "已完结",
];
pub const LIVE_KEYWORDS: &[&str] = &["进行中", "报名中"];
pub const META_PATTERNS: &[&str] = &[
    "板块",
    "类别",
    "使用指南",
    "新人必看",
    "q&a",
    "答疑",
    "问题汇总",
    "补偿公告",
    "服务中断",
    "异常提示",
    "说明及",
    "课前说明",
    "回放资料",
    "结营作业",
    "作品提交指南",
    "赛事速递",
    "作品集",
    "订阅模式",
    "结营",
    "投稿指南",
];
const HIGH_VIEWS: u64 = 500;
const HIGH_POSTS: u64 = 20;
const HIGH_LIKES: u64 = 20;
const SEARCH_HIGH_POSTS: u64 = 50;
const SEARCH_HIGH_LIKES: u64 = 50;

#[derive(Debug, Clone, Default)]
struct MergedTopic {
    topic: RawTopic,
    from_scanned: bool,
    from_pinned: bool,
    from_search: bool,
}

fn merge_topic(
    merged: &mut BTreeMap<u64, MergedTopic>,
    raw: &RawTopic,
    mark: impl FnOnce(&mut MergedTopic),
) {
    match merged.get_mut(&raw.id) {
        Some(existing) => {
            existing.topic.merge_from(raw);
            mark(existing);
        }
        None => {
            let mut entry = MergedTopic {
                topic: raw.clone(),
                ..Default::default()
            };
            mark(&mut entry);
            merged.insert(raw.id, entry);
        }
    }
}

pub fn is_meta_title(title: &str) -> bool {
    let lower = clean_title(title).to_lowercase();
    if META_PATTERNS.iter().any(|pattern| lower.contains(pattern)) {
        return true;
    }
    lower.starts_with("关于")
        && (lower.contains("专区") || lower.contains("板块") || lower.contains("类别"))
}

fn contains_any(title: &str, keywords: &[&str]) -> bool {
    let lower = title.to_lowercase();
    keywords
        .iter()
        .any(|keyword| lower.contains(&keyword.to_lowercase()))
}

fn keyword_matches(topic: &RawTopic, keywords: &[String]) -> bool {
    if keywords.is_empty() {
        return false;
    }
    let title = topic.title.to_lowercase();
    let tags: Vec<String> = topic.tags.iter().map(|tag| tag.to_lowercase()).collect();
    keywords
        .iter()
        .any(|keyword| title.contains(keyword) || tags.iter().any(|tag| tag.contains(keyword)))
}

/// 合并分类扫描、置顶与关键词搜索结果，按规则筛选并去重，返回活动候选话题。
pub fn discover_candidates(
    category_topics: &[RawTopic],
    pinned_topics: &[RawTopic],
    search_topics: &[RawTopic],
    config: &Config,
) -> Vec<RawTopic> {
    let mut merged: BTreeMap<u64, MergedTopic> = BTreeMap::new();
    for raw in category_topics {
        merge_topic(&mut merged, raw, |entry| entry.from_scanned = true);
    }
    for raw in pinned_topics {
        if raw.pinned {
            merge_topic(&mut merged, raw, |entry| entry.from_pinned = true);
        }
    }
    for raw in search_topics {
        merge_topic(&mut merged, raw, |entry| entry.from_search = true);
    }

    let overrides: HashMap<u64, &ActivityOverride> = config
        .activity_overrides
        .iter()
        .map(|item| (item.topic_id, item))
        .collect();
    let strong_categories: HashSet<u64> =
        config.activity_strong_categories.iter().copied().collect();
    let search_categories: HashSet<u64> =
        config.activity_search_categories.iter().copied().collect();
    let keywords: Vec<String> = config
        .activity_keywords
        .iter()
        .map(|keyword| keyword.trim().to_lowercase())
        .filter(|keyword| !keyword.is_empty())
        .collect();

    let mut included = Vec::new();
    for (id, entry) in merged {
        let topic = entry.topic;
        let keyword_match = keyword_matches(&topic, &keywords);
        let meta = is_meta_title(&topic.title);
        let in_strong_category = topic
            .category_id
            .is_some_and(|category_id| strong_categories.contains(&category_id));
        let pinned_signal = entry.from_pinned || topic.pinned;
        let strong = in_strong_category || (pinned_signal && keyword_match);
        let scanned_high = topic.views.unwrap_or(0) >= HIGH_VIEWS
            || topic.posts_count.unwrap_or(0) >= HIGH_POSTS
            || topic.like_count.unwrap_or(0) >= HIGH_LIKES;
        let search_high = topic.views.unwrap_or(0) >= HIGH_VIEWS
            || topic.posts_count.unwrap_or(0) >= SEARCH_HIGH_POSTS
            || topic.like_count.unwrap_or(0) >= SEARCH_HIGH_LIKES;
        let search_allowed = topic
            .category_id
            .is_some_and(|category_id| search_categories.contains(&category_id));
        let weak = keyword_match
            && (pinned_signal
                || (entry.from_scanned && scanned_high)
                || (entry.from_search && search_allowed && search_high));

        let mut include = (strong || weak) && !meta;
        if let Some(override_item) = overrides.get(&id)
            && let Some(force) = override_item.include
        {
            include = force;
        }
        if include {
            included.push(topic);
        }
    }

    included.sort_by(|a, b| {
        b.pinned
            .cmp(&a.pinned)
            .then_with(|| b.created_at.cmp(&a.created_at))
            .then_with(|| b.views.unwrap_or(0).cmp(&a.views.unwrap_or(0)))
            .then_with(|| b.id.cmp(&a.id))
    });
    included.truncate(config.activity_max_topics);
    included
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityEvaluation {
    pub status: ActivityStatus,
    pub start: Option<NaiveDate>,
    pub end: Option<NaiveDate>,
    pub month: Option<String>,
}

fn timestamp_date(value: &str) -> Option<NaiveDate> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|parsed| parsed.with_timezone(&chrono::Utc).date_naive())
}

fn full_date_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(\d{4})\s*[年./\-]\s*(\d{1,2})\s*[月./\-]\s*(\d{1,2})\s*日?\s*[-~—–至到]\s*(?:(\d{4})\s*[年./\-]\s*)?(\d{1,2})\s*[月./\-]\s*(\d{1,2})\s*日?",
        )
        .expect("valid full date regex")
    })
}

fn chinese_range_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(\d{1,2})\s*月\s*(\d{1,2})\s*日?\s*[-~—–至到]\s*(\d{1,2})\s*月\s*(\d{1,2})\s*日?",
        )
        .expect("valid chinese date regex")
    })
}

fn short_range_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(\d{1,2})\s*[./]\s*(\d{1,2})\s*[-~—–至到]\s*(\d{1,2})\s*[./]\s*(\d{1,2})")
            .expect("valid short date regex")
    })
}

fn resolve_year(reference: NaiveDate, month: u32, day: u32) -> Option<NaiveDate> {
    let mut year = reference.year();
    let mut date = NaiveDate::from_ymd_opt(year, month, day)?;
    if date < reference - Duration::days(180) {
        year += 1;
        date = NaiveDate::from_ymd_opt(year, month, day)?;
    } else if date > reference + Duration::days(180) {
        year -= 1;
        date = NaiveDate::from_ymd_opt(year, month, day)?;
    }
    Some(date)
}

fn build_short_range(
    reference: NaiveDate,
    start_month: u32,
    start_day: u32,
    end_month: u32,
    end_day: u32,
) -> Option<(NaiveDate, NaiveDate)> {
    let start = resolve_year(reference, start_month, start_day)?;
    let mut end_year = start.year();
    let mut end = NaiveDate::from_ymd_opt(end_year, end_month, end_day)?;
    if end < start {
        end_year += 1;
        end = NaiveDate::from_ymd_opt(end_year, end_month, end_day)?;
    }
    Some((start, end))
}

/// 从标题中解析日期区间，例如 `2026.12.1-12.31`、`4 月 22 日 - 5 月 12 日`、`（10.26-11.8）`。
pub fn parse_date_range(title: &str, reference: NaiveDate) -> Option<(NaiveDate, NaiveDate)> {
    for captures in full_date_regex().captures_iter(title) {
        let year: i32 = captures.get(1)?.as_str().parse().ok()?;
        let month: u32 = captures.get(2)?.as_str().parse().ok()?;
        let day: u32 = captures.get(3)?.as_str().parse().ok()?;
        let Some(start) = NaiveDate::from_ymd_opt(year, month, day) else {
            continue;
        };
        let end_year: i32 = match captures.get(4) {
            Some(value) => match value.as_str().parse() {
                Ok(value) => value,
                Err(_) => continue,
            },
            None => start.year(),
        };
        let end_month: u32 = captures.get(5)?.as_str().parse().ok()?;
        let end_day: u32 = captures.get(6)?.as_str().parse().ok()?;
        let mut end = match NaiveDate::from_ymd_opt(end_year, end_month, end_day) {
            Some(value) => value,
            None => continue,
        };
        if end < start && captures.get(4).is_none() {
            end = match NaiveDate::from_ymd_opt(end_year + 1, end_month, end_day) {
                Some(value) => value,
                None => continue,
            };
        }
        if end >= start {
            return Some((start, end));
        }
    }

    for captures in chinese_range_regex().captures_iter(title) {
        let sm: u32 = captures.get(1)?.as_str().parse().ok()?;
        let sd: u32 = captures.get(2)?.as_str().parse().ok()?;
        let em: u32 = captures.get(3)?.as_str().parse().ok()?;
        let ed: u32 = captures.get(4)?.as_str().parse().ok()?;
        if let Some(range) = build_short_range(reference, sm, sd, em, ed) {
            return Some(range);
        }
    }

    for captures in short_range_regex().captures_iter(title) {
        let sm: u32 = captures.get(1)?.as_str().parse().ok()?;
        let sd: u32 = captures.get(2)?.as_str().parse().ok()?;
        let em: u32 = captures.get(3)?.as_str().parse().ok()?;
        let ed: u32 = captures.get(4)?.as_str().parse().ok()?;
        if let Some(range) = build_short_range(reference, sm, sd, em, ed) {
            return Some(range);
        }
    }

    None
}

pub fn evaluate_activity(raw: &RawTopic, today: NaiveDate, config: &Config) -> ActivityEvaluation {
    let override_item = config
        .activity_overrides
        .iter()
        .find(|item| item.topic_id == raw.id);
    let title = clean_title(&raw.title);
    let created_date = raw.created_at.as_deref().and_then(timestamp_date);
    let reference = created_date.unwrap_or(today);
    let parsed = parse_date_range(&title, reference);

    let forced_status = override_item
        .and_then(|item| item.normalized_status())
        .and_then(|status| ActivityStatus::from_override(&status));

    let override_start = override_item.and_then(|item| item.parsed_start());
    let override_end = override_item.and_then(|item| item.parsed_end());
    let effective_start = override_start.or(parsed.map(|(start, _)| start));
    let effective_end = override_end.or(parsed.map(|(_, end)| end));

    let status = if let Some(status) = forced_status {
        status
    } else if contains_any(&title, END_KEYWORDS) {
        ActivityStatus::Past
    } else if effective_start.is_some() || effective_end.is_some() {
        if effective_start.is_some_and(|start| today < start) {
            ActivityStatus::Upcoming
        } else if effective_end.is_some_and(|end| today > end) {
            ActivityStatus::Past
        } else {
            ActivityStatus::Live
        }
    } else if contains_any(&title, LIVE_KEYWORDS) {
        ActivityStatus::Live
    } else if let Some(created) = created_date {
        if (today - created).num_days() > config.activity_live_window_days {
            ActivityStatus::Past
        } else {
            ActivityStatus::Live
        }
    } else {
        ActivityStatus::Live
    };

    let start = effective_start.or(created_date);
    let end = effective_end;
    let month = start.map(|date| format!("{:04}-{:02}", date.year(), date.month()));

    ActivityEvaluation {
        status,
        start,
        end,
        month,
    }
}

fn format_date(date: Option<NaiveDate>) -> Option<String> {
    date.map(|value| value.format("%Y-%m-%d").to_string())
}

fn sort_live(a: &ActivityItem, b: &ActivityItem) -> std::cmp::Ordering {
    b.pinned
        .cmp(&a.pinned)
        .then_with(|| match (&a.end, &b.end) {
            (Some(left), Some(right)) => left.cmp(right),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        })
        .then_with(|| b.views.unwrap_or(0).cmp(&a.views.unwrap_or(0)))
        .then_with(|| b.topic_id.cmp(&a.topic_id))
}

fn sort_upcoming(a: &ActivityItem, b: &ActivityItem) -> std::cmp::Ordering {
    b.pinned
        .cmp(&a.pinned)
        .then_with(|| match (&a.start, &b.start) {
            (Some(left), Some(right)) => left.cmp(right),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        })
        .then_with(|| b.views.unwrap_or(0).cmp(&a.views.unwrap_or(0)))
        .then_with(|| b.topic_id.cmp(&a.topic_id))
}

fn sort_recent_past(a: &ActivityItem, b: &ActivityItem) -> std::cmp::Ordering {
    b.pinned
        .cmp(&a.pinned)
        .then_with(|| match (&a.end, &b.end) {
            (Some(left), Some(right)) => right.cmp(left),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        })
        .then_with(|| match (&a.start, &b.start) {
            (Some(left), Some(right)) => right.cmp(left),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        })
        .then_with(|| b.views.unwrap_or(0).cmp(&a.views.unwrap_or(0)))
        .then_with(|| b.topic_id.cmp(&a.topic_id))
}

pub fn compute_activities(
    candidates: &[RawTopic],
    categories: &HashMap<u64, String>,
    config: &Config,
    today: NaiveDate,
) -> Activities {
    let excluded: HashSet<u64> = config
        .activity_overrides
        .iter()
        .filter(|item| item.include == Some(false))
        .map(|item| item.topic_id)
        .collect();

    let mut live = Vec::new();
    let mut upcoming = Vec::new();
    let mut recent_past = Vec::new();
    let mut months: BTreeMap<String, u64> = BTreeMap::new();
    let mut total = 0u64;

    for raw in candidates {
        if excluded.contains(&raw.id) {
            continue;
        }
        let evaluation = evaluate_activity(raw, today, config);
        let item = ActivityItem {
            topic_id: raw.id,
            title: truncate_chars(&clean_title(&raw.title), TITLE_MAX_CHARS),
            tag: raw
                .category_id
                .and_then(|category_id| categories.get(&category_id).cloned())
                .map(|name| truncate_chars(&name, 20)),
            status: evaluation.status,
            start: format_date(evaluation.start),
            end: format_date(evaluation.end),
            views: raw.views,
            posts: raw.posts_count,
            pinned: raw.pinned,
            url: topic_url(raw.id),
        };
        total += 1;
        if let Some(month) = evaluation.month {
            *months.entry(month).or_insert(0) += 1;
        }
        match evaluation.status {
            ActivityStatus::Live => live.push(item),
            ActivityStatus::Upcoming => upcoming.push(item),
            ActivityStatus::Past => recent_past.push(item),
        }
    }

    let live_count = live.len() as u64;
    let upcoming_count = upcoming.len() as u64;
    let past_count = recent_past.len() as u64;
    let month_count = months.len() as u64;

    live.sort_by(sort_live);
    upcoming.sort_by(sort_upcoming);
    recent_past.sort_by(sort_recent_past);
    live.truncate(ACTIVITY_LIST_MAX);
    upcoming.truncate(ACTIVITY_LIST_MAX);
    recent_past.truncate(ACTIVITY_LIST_MAX);

    let monthly = months
        .into_iter()
        .rev()
        .take(MONTHLY_MAX)
        .rev()
        .map(|(month, count)| MonthCount { month, count })
        .collect();

    Activities {
        stats: ActivityStats {
            total,
            live: live_count,
            upcoming: upcoming_count,
            past: past_count,
            months: month_count,
        },
        monthly,
        live,
        upcoming,
        recent_past,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(text: &str) -> NaiveDate {
        NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap()
    }

    fn topic(id: u64, title: &str, category: Option<u64>, created: &str) -> RawTopic {
        RawTopic {
            id,
            title: title.to_string(),
            category_id: category,
            views: Some(100),
            posts_count: Some(5),
            reply_count: Some(1),
            like_count: Some(5),
            created_at: Some(format!("{created}T00:00:00Z")),
            last_posted_at: None,
            pinned: false,
            tags: Vec::new(),
        }
    }

    fn categories() -> HashMap<u64, String> {
        HashMap::from([
            (29, "福利活动".to_string()),
            (44, "官方训练营".to_string()),
            (4, "官方公告".to_string()),
        ])
    }

    #[test]
    fn parses_date_range_variants() {
        let reference = date("2026-12-27");
        assert_eq!(
            parse_date_range("TRAE 社区双周互动挑战（10.26-11.8）", reference),
            Some((date("2026-10-26"), date("2026-11-08")))
        );
        assert_eq!(
            parse_date_range("第一期开启！5.25-6.7", date("2026-05-25")),
            Some((date("2026-05-25"), date("2026-06-07")))
        );
        assert_eq!(
            parse_date_range("优速通抽奖 4 月 22 日 - 5 月 12 日", date("2026-04-22")),
            Some((date("2026-04-22"), date("2026-05-12")))
        );
        assert_eq!(
            parse_date_range("活动时间：2026.12.1-12.31", reference),
            Some((date("2026-12-01"), date("2026-12-31")))
        );
        assert_eq!(
            parse_date_range("活动时间：2026-12-01 ~ 2027-01-15", reference),
            Some((date("2026-12-01"), date("2027-01-15")))
        );
        assert_eq!(
            parse_date_range("跨年活动（12.20-1.5）", date("2026-12-10")),
            Some((date("2026-12-20"), date("2027-01-05")))
        );
        assert_eq!(parse_date_range("没有日期的活动标题", reference), None);
    }

    #[test]
    fn end_keywords_win_over_dates() {
        let config = Config::default();
        let raw = topic(
            1,
            "（已结束，已开奖）【有奖征集】未来日期活动（12.1-12.31）",
            Some(29),
            "2026-11-01",
        );
        let evaluation = evaluate_activity(&raw, date("2026-12-27"), &config);
        assert_eq!(evaluation.status, ActivityStatus::Past);
        assert_eq!(evaluation.start, Some(date("2026-12-01")));
        assert_eq!(evaluation.end, Some(date("2026-12-31")));
        assert_eq!(evaluation.month.as_deref(), Some("2026-12"));
    }

    #[test]
    fn date_range_inference() {
        let config = Config::default();
        let upcoming = topic(
            2,
            "【有奖活动】冬季挑战赛（1.5-1.20）",
            Some(29),
            "2026-12-27",
        );
        let eval = evaluate_activity(&upcoming, date("2026-12-27"), &config);
        assert_eq!(eval.status, ActivityStatus::Upcoming);
        assert_eq!(eval.start, Some(date("2027-01-05")));

        let live = topic(
            3,
            "【有奖活动】进行中的挑战（12.20-1.5）",
            Some(29),
            "2026-12-15",
        );
        let eval = evaluate_activity(&live, date("2026-12-27"), &config);
        assert_eq!(eval.status, ActivityStatus::Live);

        let past = topic(
            4,
            "【有奖活动】已过期挑战（10.1-10.7）",
            Some(29),
            "2026-10-01",
        );
        let eval = evaluate_activity(&past, date("2026-12-27"), &config);
        assert_eq!(eval.status, ActivityStatus::Past);
        assert_eq!(eval.month.as_deref(), Some("2026-10"));
    }

    #[test]
    fn missing_dates_use_live_window() {
        let config = Config::default();
        let fresh = topic(5, "圣诞一起 VibeCoding！周边等你拿", Some(29), "2026-12-21");
        assert_eq!(
            evaluate_activity(&fresh, date("2026-12-27"), &config).status,
            ActivityStatus::Live
        );

        let old = topic(6, "1024 Builder 名人堂上线", Some(29), "2026-10-24");
        assert_eq!(
            evaluate_activity(&old, date("2026-12-27"), &config).status,
            ActivityStatus::Past
        );

        let explicit_live = topic(
            7,
            "【长期置顶】福利活动合集（进行中）",
            Some(29),
            "2026-06-01",
        );
        assert_eq!(
            evaluate_activity(&explicit_live, date("2026-12-27"), &config).status,
            ActivityStatus::Live
        );
    }

    #[test]
    fn override_forces_status_and_dates() {
        let mut config = Config::default();
        config.activity_overrides.push(ActivityOverride {
            topic_id: 8,
            include: Some(true),
            status: Some("past".to_string()),
            start: Some("2026-11-01".to_string()),
            end: Some("2026-11-30".to_string()),
        });
        let raw = topic(8, "自定义活动", Some(29), "2026-11-01");
        let eval = evaluate_activity(&raw, date("2026-12-27"), &config);
        assert_eq!(eval.status, ActivityStatus::Past);
        assert_eq!(eval.start, Some(date("2026-11-01")));
        assert_eq!(eval.end, Some(date("2026-11-30")));
        assert_eq!(eval.month.as_deref(), Some("2026-11"));
    }

    #[test]
    fn discovers_strong_and_keyword_gated_candidates() {
        let config = Config::default();
        let strong = topic(
            10,
            "圣诞一起 VibeCoding！周边等你拿",
            Some(29),
            "2026-12-21",
        );
        let meta = topic(
            11,
            "社区福利活动板块｜Build、分享、赢奖励",
            Some(29),
            "2026-03-05",
        );
        let homework = topic(
            12,
            "【第五期结营作业】我用 TRAE 做了一个视频",
            Some(44),
            "2026-12-25",
        );
        let camp = topic(13, "📕 课前说明｜TRAE 训练营第一期", Some(44), "2026-11-01");
        let camp_notice = RawTopic {
            posts_count: Some(60),
            ..topic(
                14,
                "报名已结束｜官方训练营第四期，带你玩转抖音兴趣卡",
                Some(44),
                "2026-11-01",
            )
        };
        let announcement = RawTopic {
            posts_count: Some(115),
            ..topic(
                15,
                "（已结束、已开奖）🎁【分享 Demo 赢积分】TRAE 一键部署上线",
                Some(4),
                "2026-11-12",
            )
        };
        let noise = RawTopic {
            posts_count: Some(69),
            ..topic(
                16,
                "📢 关于 TRAE 宝限免活动的说明及积分补偿公告",
                Some(4),
                "2026-11-09",
            )
        };
        let intro = RawTopic {
            posts_count: Some(67),
            ..topic(19, "关于大赛初赛专区", Some(38), "2026-06-08")
        };
        let collection = RawTopic {
            posts_count: Some(60),
            ..topic(
                20,
                "【AI无限职场】SOLO挑战赛全量作品集｜SOLO MTC X 飞书多维表格",
                Some(35),
                "2026-04-27",
            )
        };
        let search_noise = topic(17, "【生活娱乐赛道】有奖参与小游戏", Some(40), "2026-10-01");
        let search_official = RawTopic {
            posts_count: Some(66),
            ..topic(
                18,
                "📢【公告】TRAE AI 全国大学生创造力大赛正式开启",
                Some(45),
                "2026-11-18",
            )
        };
        let search_chatter = RawTopic {
            posts_count: Some(77),
            ..topic(21, "赢 SOLO 中国版邀请码", Some(11), "2026-04-01")
        };
        let search_zone = RawTopic {
            posts_count: Some(64),
            ..topic(
                22,
                "🎉 1000份特别参与奖等你来拿，社区发帖提交大赛作品就能参与抽奖！",
                Some(35),
                "2026-05-01",
            )
        };

        let candidates = discover_candidates(
            &[
                strong.clone(),
                meta,
                homework,
                camp,
                camp_notice.clone(),
                announcement.clone(),
                noise,
                intro,
                collection,
            ],
            &[],
            &[
                search_noise,
                search_official.clone(),
                search_chatter,
                search_zone,
            ],
            &config,
        );
        let ids: Vec<u64> = candidates.iter().map(|item| item.id).collect();
        assert!(ids.contains(&10));
        assert!(ids.contains(&14));
        assert!(ids.contains(&15));
        assert!(ids.contains(&18));
        assert!(ids.contains(&22), "官方活动专区的高互动公告应纳入");
        assert!(!ids.contains(&21), "非活动分类的讨论帖不应纳入");
        assert!(!ids.contains(&11), "板块介绍应被排除");
        assert!(!ids.contains(&12), "训练营作业应被关键词门控排除");
        assert!(!ids.contains(&13), "课前说明应被排除");
        assert!(!ids.contains(&16), "补偿公告应被排除");
        assert!(!ids.contains(&17), "低互动搜索结果应被排除");
        assert!(!ids.contains(&19), "“关于…专区”介绍帖应被排除");
        assert!(!ids.contains(&20), "作品集合帖应被排除");
    }

    #[test]
    fn deduplicates_by_topic_id_and_merges_fields() {
        let config = Config::default();
        let a = RawTopic {
            pinned: true,
            views: None,
            ..topic(20, "TRAE 年终嘉年华", Some(29), "2026-12-23")
        };
        let b = RawTopic {
            views: Some(999),
            posts_count: Some(50),
            ..topic(20, "TRAE 年终嘉年华", Some(29), "2026-12-23")
        };
        let candidates = discover_candidates(&[b], &[a], &[], &config);
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].views, Some(999));
        assert!(candidates[0].pinned);
    }

    #[test]
    fn computes_stats_monthly_and_sorting() {
        let config = Config::default();
        let mut pinned_live = topic(30, "TRAE 2026 年终回顾嘉年华", Some(29), "2026-12-23");
        pinned_live.pinned = true;
        pinned_live.views = Some(1500);
        let live_soon = RawTopic {
            views: Some(500),
            ..topic(31, "有奖活动（12.20-12.28）", Some(29), "2026-12-20")
        };
        let live_later = RawTopic {
            views: Some(900),
            ..topic(32, "有奖活动（12.20-12.31）", Some(29), "2026-12-20")
        };
        let upcoming = topic(33, "有奖活动（1.5-1.20）", Some(29), "2026-12-27");
        let past_new = topic(
            34,
            "（已结束，已开奖）有奖征集 11 月",
            Some(29),
            "2026-11-01",
        );
        let past_old = topic(
            35,
            "（已结束，已开奖）有奖征集 10 月",
            Some(29),
            "2026-10-01",
        );

        let activities = compute_activities(
            &[
                past_old,
                live_later,
                pinned_live,
                upcoming,
                past_new,
                live_soon,
            ],
            &categories(),
            &config,
            date("2026-12-27"),
        );
        assert_eq!(activities.stats.total, 6);
        assert_eq!(activities.stats.live, 3);
        assert_eq!(activities.stats.upcoming, 1);
        assert_eq!(activities.stats.past, 2);
        assert_eq!(activities.stats.months, 4);
        assert_eq!(
            activities
                .monthly
                .iter()
                .map(|item| item.month.as_str())
                .collect::<Vec<_>>(),
            vec!["2026-10", "2026-11", "2026-12", "2027-01"]
        );
        // 置顶优先
        assert_eq!(activities.live[0].topic_id, 30);
        assert_eq!(activities.live[0].tag.as_deref(), Some("福利活动"));
        // 结束日期早的在前
        assert_eq!(activities.live[1].topic_id, 31);
        assert_eq!(activities.live[2].topic_id, 32);
        // 往期按结束日期倒序（无 end 用 start 排序）
        assert_eq!(activities.recent_past[0].topic_id, 34);
        assert_eq!(activities.recent_past[1].topic_id, 35);
    }
}
