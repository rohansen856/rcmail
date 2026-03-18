'use client';

import { useState } from 'react';
import { useRouter } from 'next/navigation';
import { Plus, Mail, Send, FileText, Trash2, Archive, AlertCircle, LogOut, Menu, X, Settings } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { useUIStore, useAuthStore } from '@/lib/store';
import { apiClient } from '@/lib/api-client';
import { useToast } from '@/hooks/use-toast';

const MAILBOXES = [
  { id: 'inbox', name: 'Inbox', icon: Mail },
  { id: 'sent', name: 'Sent', icon: Send },
  { id: 'draft', name: 'Drafts', icon: FileText },
  { id: 'archive', name: 'Archive', icon: Archive },
  { id: 'spam', name: 'Spam', icon: AlertCircle },
  { id: 'trash', name: 'Trash', icon: Trash2 },
];

export function Sidebar() {
  const router = useRouter();
  const { toast } = useToast();
  const { activeMailbox, setActiveMailbox, setShowCompose, sidebarOpen, setSidebarOpen } = useUIStore();
  const { user, logout } = useAuthStore();
  const [loading, setLoading] = useState(false);

  const handleLogout = async () => {
    setLoading(true);
    try {
      await apiClient.post('/auth/logout', {});
      apiClient.clearTokens();
      logout();
      router.push('/auth/login');
    } catch (error: any) {
      toast({
        title: 'Error',
        description: error.message || 'Failed to logout',
        variant: 'destructive',
      });
    } finally {
      setLoading(false);
    }
  };

  return (
    <>
      {/* Mobile menu button */}
      <div className="fixed top-0 left-0 right-0 z-50 md:hidden bg-background border-b border-border p-4 flex items-center justify-between">
        <div className="text-sm font-semibold">RCMail</div>
        <Button
          variant="ghost"
          size="icon"
          onClick={() => setSidebarOpen(!sidebarOpen)}
        >
          {sidebarOpen ? <X className="h-5 w-5" /> : <Menu className="h-5 w-5" />}
        </Button>
      </div>

      {/* Sidebar overlay for mobile */}
      {sidebarOpen && (
        <div
          className="fixed inset-0 z-40 bg-black/50 md:hidden"
          onClick={() => setSidebarOpen(false)}
        />
      )}

      {/* Sidebar */}
      <aside className={`
        fixed md:relative z-40
        left-0 top-0 h-screen
        w-64 bg-background border-r border-border
        transform transition-transform md:transform-none
        ${sidebarOpen ? 'translate-x-0' : '-translate-x-full'}
        md:translate-x-0 overflow-y-auto pt-16 md:pt-0
      `}>
        <div className="p-4 space-y-4">
          {/* Compose button */}
          <Button
            className="w-full"
            onClick={() => {
              setShowCompose(true);
              setSidebarOpen(false);
            }}
          >
            <Plus className="h-4 w-4 mr-2" />
            Compose
          </Button>

          {/* Mailboxes */}
          <nav className="space-y-1">
            <div className="text-xs font-semibold text-muted-foreground px-2 py-2">MAILBOXES</div>
            {MAILBOXES.map((mailbox) => {
              const Icon = mailbox.icon;
              const isActive = activeMailbox === mailbox.id;
              return (
                <button
                  key={mailbox.id}
                  onClick={() => {
                    setActiveMailbox(mailbox.id);
                    setSidebarOpen(false);
                  }}
                  className={`w-full flex items-center px-4 py-2 text-sm rounded-lg transition-colors ${
                    isActive
                      ? 'bg-primary text-primary-foreground'
                      : 'text-foreground hover:bg-muted'
                  }`}
                >
                  <Icon className="h-4 w-4 mr-3 flex-shrink-0" />
                  <span>{mailbox.name}</span>
                </button>
              );
            })}
          </nav>

          {/* Divider */}
          <div className="border-t border-border" />

          {/* User section */}
          <div className="space-y-2">
            <div className="text-xs font-semibold text-muted-foreground px-2">ACCOUNT</div>
            <button
              onClick={() => {
                router.push('/settings');
                setSidebarOpen(false);
              }}
              className="w-full flex items-center px-4 py-2 text-sm rounded-lg text-foreground hover:bg-muted transition-colors"
            >
              <Settings className="h-4 w-4 mr-3 flex-shrink-0" />
              <span>Settings</span>
            </button>
            <Button
              variant="outline"
              className="w-full"
              onClick={handleLogout}
              disabled={loading}
            >
              <LogOut className="h-4 w-4 mr-2" />
              {loading ? 'Logging out...' : 'Logout'}
            </Button>
          </div>

          {/* User info */}
          {user && (
            <div className="border-t border-border pt-4 text-xs">
              <div className="font-semibold truncate">{user.name}</div>
              <div className="text-muted-foreground truncate">{user.email}</div>
            </div>
          )}
        </div>
      </aside>
    </>
  );
}
