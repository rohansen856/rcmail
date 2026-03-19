import { create } from 'zustand';
import { User, Mailbox, Email } from './types';

// Auth Store
interface AuthStore {
  user: User | null;
  isAuthenticated: boolean;
  setUser: (user: User | null) => void;
  logout: () => void;
}

export const useAuthStore = create<AuthStore>((set) => ({
  user: null,
  isAuthenticated: false,
  setUser: (user) => set({ user, isAuthenticated: !!user }),
  logout: () => set({ user: null, isAuthenticated: false }),
}));

// UI Store - manages active mailbox, compose modal, etc
interface UIStore {
  activeMailbox: string | null;
  setActiveMailbox: (mailbox: string) => void;
  
  showCompose: boolean;
  setShowCompose: (show: boolean) => void;
  
  selectedEmails: Set<string>;
  toggleEmailSelection: (id: string) => void;
  clearSelection: () => void;
  
  searchQuery: string;
  setSearchQuery: (query: string) => void;
  
  showSettings: boolean;
  setShowSettings: (show: boolean) => void;
  
  sidebarOpen: boolean;
  setSidebarOpen: (open: boolean) => void;
}

export const useUIStore = create<UIStore>((set) => ({
  activeMailbox: 'inbox',
  setActiveMailbox: (mailbox) => set({ activeMailbox: mailbox }),
  
  showCompose: false,
  setShowCompose: (show) => set({ showCompose: show }),
  
  selectedEmails: new Set(),
  toggleEmailSelection: (id) => set((state) => {
    const newSet = new Set(state.selectedEmails);
    if (newSet.has(id)) {
      newSet.delete(id);
    } else {
      newSet.add(id);
    }
    return { selectedEmails: newSet };
  }),
  clearSelection: () => set({ selectedEmails: new Set() }),
  
  searchQuery: '',
  setSearchQuery: (query) => set({ searchQuery: query }),
  
  showSettings: false,
  setShowSettings: (show) => set({ showSettings: show }),
  
  sidebarOpen: true,
  setSidebarOpen: (open) => set({ sidebarOpen: open }),
}));

// Email Store - manages draft composition state
interface EmailComposeDraft {
  to: string[];
  cc: string[];
  bcc: string[];
  subject: string;
  body: string;
}

interface EmailStore {
  composeDraft: EmailComposeDraft;
  updateComposeDraft: (draft: Partial<EmailComposeDraft>) => void;
  resetComposeDraft: () => void;
}

const initialDraft: EmailComposeDraft = {
  to: [],
  cc: [],
  bcc: [],
  subject: '',
  body: '',
};

export const useEmailStore = create<EmailStore>((set) => ({
  composeDraft: initialDraft,
  updateComposeDraft: (draft) => set((state) => ({
    composeDraft: { ...state.composeDraft, ...draft },
  })),
  resetComposeDraft: () => set({ composeDraft: initialDraft }),
}));
