export interface Provider {
  id: string;
  name: string;
  key: string;
  /** Personal Access Token cho API quản lý (chỉ provider hỗ trợ, ví dụ Vilao). */
  pat: string;
  /** Dữ liệu đã lấy gần nhất; được lưu để còn hiện sau khi mở lại app. */
  usage_balance?: number | null;
  usage_last?: UsageLast | null;
  /** Thời gian giữa hai lần kiểm tra số dư và request cuối (giây). */
  usage_interval_secs: number;
  base_url: string;
  /** ANTHROPIC_MODEL */
  model: string;
  sonnet: string;
  opus: string;
  haiku: string;
  /** ANTHROPIC_DEFAULT_FABLE_MODEL */
  fable: string;
  /** Danh sách model đã lấy về, dùng cho dropdown. */
  models: string[];
}

export interface Snapshot {
  providers: Provider[];
  active: string | null;
  settings_path: string;
}

/** Request gần nhất của đúng key đang dùng, lấy từ lịch sử sử dụng của provider. */
export interface UsageLast {
  model: string;
  input_tokens: number;
  output_tokens: number;
  cost: number;
  latency_ms: number;
  created_at: string;
  success: boolean;
}

export interface UsageSummary {
  balance?: number;
  last?: UsageLast;
}

