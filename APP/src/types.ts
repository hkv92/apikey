export interface Provider {
  id: string;
  name: string;
  key: string;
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

