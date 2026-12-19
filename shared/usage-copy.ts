import type { UsageAction, UsagePeriod } from "./usage";

interface UsageCopy {
  locale: string;
  actions: Record<UsageAction, string>;
  title: string;
  since: (date: string) => string;
  estimatedTotal: string;
  estimateMethod: string;
  noEstimate: string;
  total: string;
  today: string;
  todayCount: string;
  floatingViewTime: string;
  viewTimeOnly: string;
  viewTimeHint: string;
  count: string;
  saved: string;
  action: string;
  countUnit: string;
  hourUnit: string;
  minuteUnit: string;
  secondUnit: string;
  trend: string;
  trendKeys: string;
  trendMetric: string;
  trendPeriod: string;
  clearFilter: string;
  recent: (period: UsagePeriod) => string;
  prior: (period: UsagePeriod) => string;
  noRecord: string;
  startRecord: string;
  loading: string;
  offline: string;
  unsupported: string;
  error: string;
  updated: (timestamp: string) => string;
  retry: string;
  countSort: string;
  timeSort: string;
  sort: string;
  localOnly: string;
  noRate: string;
  legacyViewNote: string;
  legacyCount: (count: string) => string;
  mostSaved: string;
  noRanking: string;
  savedShare: (seconds: string, percent: string) => string;
  estimateTitle: string;
  estimateExplanation: string;
  perAction: string;
  rateInput: (action: string) => string;
  covered: (covered: string, total: string, time: string) => string;
  editHint: string;
  reset: string;
  apply: string;
  close: string;
}

const zh: UsageCopy = {
  locale: "zh-CN",
  actions: {
    "window-drag.commit": "拖拽缩放",
    "floating-stash.view": "悬浮查看",
    "toggle-window-topmost": "窗口置顶",
    "edge-hide.view": "贴边呼出",
    "mouse-gesture": "鼠标手势",
    shortcut: "触发快捷键",
    "window-layout.restore": "窗口布局",
  },
  title: "使用统计",
  since: date => "自 " + date + " 起",
  estimatedTotal: "累计预估节省时间",
  estimateMethod: "估算方式",
  noEstimate: "暂无估算",
  total: "累计触发",
  today: "今天",
  todayCount: "今日触发",
  floatingViewTime: "悬浮查看时长",
  viewTimeOnly: "不计入省时",
  viewTimeHint: "有效悬浮查看的累计时长，单独记录，不计入预估省时。",
  count: "次数",
  saved: "省时",
  action: "操作",
  countUnit: "次",
  hourUnit: "小时",
  minuteUnit: "分",
  secondUnit: "秒",
  trend: "每日趋势",
  trendKeys: "每日趋势，按左右方向键查看每天的记录",
  trendMetric: "趋势指标",
  trendPeriod: "趋势日期范围",
  clearFilter: "清除操作筛选",
  recent: period => "近 " + period + " 天",
  prior: period => "前 " + period + " 天",
  noRecord: "未开始记录",
  startRecord: "完成一次窗口拖拽后，这里会显示使用记录。",
  loading: "正在读取使用统计…",
  offline: "助手未连接",
  unsupported: "当前助手版本仅支持今日统计",
  error: "暂时无法读取使用统计",
  updated: timestamp => "更新于 " + timestamp,
  retry: "重试",
  countSort: "按使用次数",
  timeSort: "按节省时间",
  sort: "操作明细排序",
  localOnly: "仅保存在本机",
  noRate: "未估时",
  legacyViewNote: "旧版收纳和贴边恢复记录只计次数。",
  legacyCount: count => "另有 " + count + " 次旧记录",
  mostSaved: "累计最省时的操作",
  noRanking: "有操作参与估算后，这里会显示最省时的一项。",
  savedShare: (seconds, percent) => "预估节省 " + seconds + "，占累计省时的 " + percent + "。",
  estimateTitle: "省时是怎样估算的？",
  estimateExplanation: "各项有效次数乘以每次省时，再相加。悬浮查看和贴边呼出按省去的切换时间估算。展开后连续查看满 0.5 秒或主动点击，计 1 次。查看时长单独记录。",
  perAction: "每次省时（秒）",
  rateInput: action => action + "每次省时秒数",
  covered: (covered, total, time) => "共 " + covered + " / " + total + " 次参与估算，预计节省 " + time + "。",
  editHint: "默认秒数是可调整的参考值，未经实测。你可以按自己的习惯填写，留空或填 0 可排除该项。",
  reset: "恢复参考值",
  apply: "应用到看板",
  close: "关闭",
};

const en: UsageCopy = {
  locale: "en-US",
  actions: {
    "window-drag.commit": "Drag & resize",
    "floating-stash.view": "Floating view",
    "toggle-window-topmost": "Always on top",
    "edge-hide.view": "Edge reveal",
    "mouse-gesture": "Mouse gestures",
    shortcut: "Send shortcut",
    "window-layout.restore": "Window layouts",
  },
  title: "Usage statistics",
  since: date => "Since " + date,
  estimatedTotal: "Estimated time saved to date",
  estimateMethod: "How we estimate",
  noEstimate: "No estimate yet",
  total: "All-time triggers",
  today: "Today",
  todayCount: "Today’s triggers",
  floatingViewTime: "Floating view time",
  viewTimeOnly: "Excluded from savings",
  viewTimeHint: "Total time spent in qualifying floating views, tracked separately from estimated savings.",
  count: "Count",
  saved: "Time saved",
  action: "Action",
  countUnit: "",
  hourUnit: "h",
  minuteUnit: "m",
  secondUnit: "s",
  trend: "Daily trend",
  trendKeys: "Daily trend. Use the left and right arrow keys to browse by date.",
  trendMetric: "Trend metric",
  trendPeriod: "Trend date range",
  clearFilter: "Clear action filter",
  recent: period => "Last " + period + " days",
  prior: period => "Prior " + period + " days",
  noRecord: "Before tracking began",
  startRecord: "Complete a window drag to see your usage here.",
  loading: "Loading usage statistics…",
  offline: "Helper disconnected",
  unsupported: "This helper version only reports today’s usage",
  error: "Couldn’t load usage statistics",
  updated: timestamp => "Updated " + timestamp,
  retry: "Retry",
  countSort: "By usage",
  timeSort: "By time saved",
  sort: "Sort action details",
  localOnly: "Stored on this device",
  noRate: "No estimate",
  legacyViewNote: "Older floating and edge records contribute to counts only.",
  legacyCount: count => "Plus " + count + " older",
  mostSaved: "Most time saved overall",
  noRanking: "Your top time saver will appear after an action qualifies for an estimate.",
  savedShare: (seconds, percent) => "Saved an estimated " + seconds + ", or " + percent + " of the total.",
  estimateTitle: "How is time saved estimated?",
  estimateExplanation: "We multiply each qualifying count by the seconds saved and add the results. Floating views and edge reveals save switching time. Each opening counts once after 0.5 seconds of continuous viewing or a click. Viewing time is tracked separately.",
  perAction: "Seconds saved each",
  rateInput: action => "Seconds saved per use of " + action,
  covered: (covered, total, time) => covered + " of " + total + " triggers contribute to the estimated " + time + " saved.",
  editHint: "The defaults are adjustable assumptions. Enter the seconds you typically save per action, or leave it blank or enter 0 to exclude it.",
  reset: "Restore defaults",
  apply: "Apply to dashboard",
  close: "Close",
};

export function usageCopy(english: boolean) {
  return english ? en : zh;
}

export function usageDateLabel(date: string, locale: string, long = false) {
  return new Intl.DateTimeFormat(locale, long
    ? { year: "numeric", month: "short", day: "numeric", timeZone: "UTC" }
    : { month: "numeric", day: "numeric", timeZone: "UTC" }).format(new Date(date));
}

export function usageDurationParts(seconds: number, copy: UsageCopy) {
  const rounded = Math.round(seconds);
  const hours = Math.floor(rounded / 3600);
  const minutes = Math.floor(rounded / 60) % 60;
  const remainder = rounded % 60;
  const parts: { value: number; unit: string }[] = [];
  if (hours) parts.push({ value: hours, unit: copy.hourUnit });
  if (minutes) parts.push({ value: minutes, unit: copy.minuteUnit });
  if (!hours && (remainder || !minutes)) parts.push({ value: remainder, unit: copy.secondUnit });
  return parts;
}

export function usageDuration(seconds: number, copy: UsageCopy) {
  return usageDurationParts(seconds, copy)
    .map(({ value, unit }) => value.toLocaleString(copy.locale) + (copy.locale === "en-US" ? unit : " " + unit))
    .join(" ");
}
