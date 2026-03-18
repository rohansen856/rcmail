'use client';

import { useState } from 'react';
import { Star, Trash2, Archive, MoreVertical, CheckCircle2, Circle } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { useUIStore } from '@/lib/store';
import { Email } from '@/lib/types';
import { apiClient } from '@/lib/api-client';
import { useToast } from '@/hooks/use-toast';

interface EmailListProps {
  emails: Email[];
  onSelectEmail: (email: Email) => void;
  onRefresh: () => void;
  isLoading?: boolean;
}

export function EmailList({ emails, onSelectEmail, onRefresh, isLoading }: EmailListProps) {
  const { toast } = useToast();
  const { selectedEmails, toggleEmailSelection, clearSelection } = useUIStore();
  const [deleting, setDeleting] = useState<string | null>(null);

  const handleStar = async (e: React.MouseEvent, email: Email) => {
    e.stopPropagation();
    try {
      await apiClient.patch(`/emails/${email.id}`, {
        starred: !email.starred,
      });
      onRefresh();
    } catch (error: any) {
      toast({
        title: 'Error',
        description: error.message || 'Failed to update email',
        variant: 'destructive',
      });
    }
  };

  const handleDelete = async (e: React.MouseEvent, email: Email) => {
    e.stopPropagation();
    setDeleting(email.id);
    try {
      await apiClient.delete(`/emails/${email.id}`);
      toast({
        title: 'Success',
        description: 'Email deleted',
      });
      onRefresh();
    } catch (error: any) {
      toast({
        title: 'Error',
        description: error.message || 'Failed to delete email',
        variant: 'destructive',
      });
    } finally {
      setDeleting(null);
    }
  };

  const handleArchive = async (e: React.MouseEvent, email: Email) => {
    e.stopPropagation();
    try {
      await apiClient.patch(`/emails/${email.id}`, {
        labels: [...email.labels.filter(l => l !== 'inbox'), 'archive'],
      });
      onRefresh();
    } catch (error: any) {
      toast({
        title: 'Error',
        description: error.message || 'Failed to archive email',
        variant: 'destructive',
      });
    }
  };

  if (isLoading) {
    return (
      <div className="space-y-2 p-4">
        {[...Array(5)].map((_, i) => (
          <div key={i} className="h-16 bg-muted rounded animate-pulse" />
        ))}
      </div>
    );
  }

  if (emails.length === 0) {
    return (
      <div className="flex items-center justify-center h-full text-muted-foreground">
        <div className="text-center">
          <div className="text-5xl mb-4">📭</div>
          <p>No emails yet</p>
        </div>
      </div>
    );
  }

  return (
    <div className="border-t border-border">
      {/* Toolbar */}
      {selectedEmails.size > 0 && (
        <div className="bg-muted border-b border-border p-4 flex items-center gap-2">
          <span className="text-sm font-medium">{selectedEmails.size} selected</span>
          <Button
            variant="ghost"
            size="sm"
            onClick={clearSelection}
            className="ml-auto"
          >
            Clear
          </Button>
        </div>
      )}

      {/* Email items */}
      {emails.map((email) => (
        <div
          key={email.id}
          className={`flex items-center gap-3 px-4 py-3 border-b border-border hover:bg-muted transition-colors cursor-pointer ${
            email.unread ? 'bg-background' : 'bg-muted/20'
          }`}
          onClick={() => onSelectEmail(email)}
        >
          <Checkbox
            checked={selectedEmails.has(email.id)}
            onChange={() => toggleEmailSelection(email.id)}
            onClick={(e) => e.stopPropagation()}
          />

          <button
            onClick={(e) => handleStar(e, email)}
            className="flex-shrink-0 text-muted-foreground hover:text-foreground transition-colors"
          >
            <Star
              className={`h-4 w-4 ${email.starred ? 'fill-yellow-500 text-yellow-500' : ''}`}
            />
          </button>

          <div className="flex-1 min-w-0">
            <div className="flex items-center gap-2 mb-1">
              {email.unread && <div className="w-2 h-2 bg-primary rounded-full flex-shrink-0" />}
              <span className={`font-medium truncate ${email.unread ? 'font-semibold' : ''}`}>
                {email.from_name || email.from}
              </span>
            </div>
            <div className="text-sm text-muted-foreground truncate">
              {email.subject}
            </div>
          </div>

          <div className="flex-shrink-0 text-xs text-muted-foreground">
            {new Date(email.timestamp * 1000).toLocaleDateString()}
          </div>

          <DropdownMenu>
            <DropdownMenuTrigger asChild onClick={(e) => e.stopPropagation()}>
              <Button variant="ghost" size="icon" className="h-8 w-8">
                <MoreVertical className="h-4 w-4" />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <DropdownMenuItem onClick={(e) => handleArchive(e, email)}>
                <Archive className="h-4 w-4 mr-2" />
                Archive
              </DropdownMenuItem>
              <DropdownMenuItem
                onClick={(e) => handleDelete(e, email)}
                disabled={deleting === email.id}
                className="text-destructive"
              >
                <Trash2 className="h-4 w-4 mr-2" />
                {deleting === email.id ? 'Deleting...' : 'Delete'}
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      ))}
    </div>
  );
}
