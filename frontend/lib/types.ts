// Authentication
export interface AuthRequest {
  email: string;
  password: string;
}

export interface AuthResponse {
  access_token: string;
  refresh_token: string;
  user: User;
}

export interface User {
  id: string;
  email: string;
  name: string;
}

// Email
export interface Email {
  id: string;
  from: string;
  from_name: string;
  to: string[];
  cc?: string[];
  bcc?: string[];
  subject: string;
  body: string;
  body_html?: string;
  timestamp: number;
  unread: boolean;
  starred: boolean;
  labels: string[];
  attachments: Attachment[];
  thread_id?: string;
}

export interface Attachment {
  id: string;
  filename: string;
  size: number;
  mime_type: string;
  data?: string; // base64
}

export interface EmailThread {
  id: string;
  subject: string;
  from: string;
  from_name: string;
  timestamp: number;
  unread: boolean;
  starred: boolean;
  labels: string[];
  email_count: number;
  emails: Email[];
}

// Mailbox
export interface Mailbox {
  id: string;
  name: string;
  type: 'inbox' | 'sent' | 'draft' | 'trash' | 'archive' | 'spam' | 'custom';
  unread_count: number;
  total_count: number;
  icon?: string;
}

// Draft
export interface Draft {
  id: string;
  to: string[];
  cc?: string[];
  bcc?: string[];
  subject: string;
  body: string;
  attachments: Attachment[];
  created_at: number;
  updated_at: number;
}

// Search
export interface SearchResult {
  id: string;
  type: 'email' | 'draft';
  subject: string;
  from: string;
  timestamp: number;
  preview: string;
  labels: string[];
}

// Settings
export interface Settings {
  theme: 'light' | 'dark' | 'system';
  notifications_enabled: boolean;
  signature: string;
  theme_color?: string;
}

// API Error
export interface ApiError {
  message: string;
  code?: string;
  status?: number;
}
