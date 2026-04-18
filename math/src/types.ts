export type ThreadDto = {
  id: string;
  title: string;
  topic_id: string | null;
  tags: string[];
  updated_at: string;
};

export type ImageAttachmentDto = {
  data: string;
  mime: string;
};

export type MessageDto = {
  id: string;
  thread_id: string;
  role: string;
  content: string;
  created_at: string;
  images?: ImageAttachmentDto[] | null;
};

export type SettingsDto = {
  ollama_base_url: string;
  ollama_model: string;
  curriculum_version: string;
  theme: string;
  schema_version: string;
};

export type ProgressDto = {
  topic_id: string;
  lesson_id: string;
  status: string;
  updated_at: string;
};
