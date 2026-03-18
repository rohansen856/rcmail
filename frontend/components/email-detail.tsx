'use client';

import { useState } from 'react';
import { ArrowLeft, Star, Trash2, Archive, MoreVertical, Download } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Separator } from '@/components/ui/separator';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { Email } from '@/lib/types';
import { apiClient } from '@/lib/api-client';
import { useToast } from '@/hooks/use-toast';
import DOMPurify from 'dompurify';

interface EmailDetailProps {
  email: Email;
  onBack: () => void;
  onRefresh: () => void;
}

export function EmailDetail({ email, onBack, onRefresh }: EmailDetailProps) {
  const { toast } = useToast();
  const [deleting, setDeleting] = useState(false);
  const [marking, setMarking] = useState(false);

  const handleStar = async () => {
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

  const handleDelete = async () => {
    setDeleting(true);
    try {
      await apiClient.delete(`/emails/${email.id}`);
      toast({
        title: 'Success',
        description: 'Email deleted',
      });
      onBack();
    } catch (error: any) {
      toast({
        title: 'Error',
        description: error.message || 'Failed to delete email',
        variant: 'destructive',
      });
    } finally {
      setDeleting(false);
    }
  };

  const handleMarkRead = async () => {
    setMarking(true);
    try {
      await apiClient.patch(`/emails/${email.id}`, {
        unread: false,
      });
      onRefresh();
    } catch (error: any) {
      toast({
        title: 'Error',
        description: error.message || 'Failed to update email',
        variant: 'destructive',
      });
    } finally {
      setMarking(false);
    }
  };

  const handleArchive = async () => {
    try {
      await apiClient.patch(`/emails/${email.id}`, {
        labels: [...email.labels.filter(l => l !== 'inbox'), 'archive'],
      });
      onBack();
    } catch (error: any) {
      toast({
        title: 'Error',
        description: error.message || 'Failed to archive email',
        variant: 'destructive',
      });
    }
  };

  const sanitizedBody = DOMPurify.sanitize(email.body_html || `<p>${email.body}</p>`);

  return (
    <div className="h-full flex flex-col">
      {/* Header */}
      <div className="bg-background border-b border-border p-4 flex items-center gap-4">
        <Button variant="ghost" size="icon" onClick={onBack}>
          <ArrowLeft className="h-5 w-5" />
        </Button>

        <div className="flex-1">
          <h2 className="font-semibold truncate">{email.subject}</h2>
        </div>

        <Button
          variant="ghost"
          size="icon"
          onClick={handleStar}
        >
          <Star
            className={`h-5 w-5 ${email.starred ? 'fill-yellow-500 text-yellow-500' : ''}`}
          />
        </Button>

        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button variant="ghost" size="icon">
              <MoreVertical className="h-5 w-5" />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            {email.unread && (
              <DropdownMenuItem onClick={handleMarkRead} disabled={marking}>
                Mark as read
              </DropdownMenuItem>
            )}
            <DropdownMenuItem onClick={handleArchive}>
              <Archive className="h-4 w-4 mr-2" />
              Archive
            </DropdownMenuItem>
            <DropdownMenuItem
              onClick={handleDelete}
              disabled={deleting}
              className="text-destructive"
            >
              <Trash2 className="h-4 w-4 mr-2" />
              {deleting ? 'Deleting...' : 'Delete'}
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </div>

      {/* Email content */}
      <div className="flex-1 overflow-auto p-6">
        {/* From/To/Cc info */}
        <div className="mb-6">
          <div className="flex items-start gap-4 mb-3">
            <div className="flex-1">
              <div className="font-semibold text-sm">{email.from_name}</div>
              <div className="text-sm text-muted-foreground">{email.from}</div>
            </div>
            <div className="text-xs text-muted-foreground">
              {new Date(email.timestamp * 1000).toLocaleString()}
            </div>
          </div>

          <div className="text-xs space-y-1">
            <div>
              <span className="text-muted-foreground">To: </span>
              <span>{email.to.join(', ')}</span>
            </div>
            {email.cc && email.cc.length > 0 && (
              <div>
                <span className="text-muted-foreground">Cc: </span>
                <span>{email.cc.join(', ')}</span>
              </div>
            )}
          </div>
        </div>

        <Separator className="my-4" />

        {/* Body */}
        <div
          className="prose prose-invert max-w-none text-sm"
          dangerouslySetInnerHTML={{ __html: sanitizedBody }}
        />

        {/* Attachments */}
        {email.attachments && email.attachments.length > 0 && (
          <>
            <Separator className="my-4" />
            <div>
              <h4 className="font-semibold text-sm mb-3">Attachments</h4>
              <div className="space-y-2">
                {email.attachments.map((attachment) => (
                  <div
                    key={attachment.id}
                    className="flex items-center gap-2 p-2 bg-muted rounded border border-border hover:bg-muted/80 transition-colors cursor-pointer"
                  >
                    <Download className="h-4 w-4 text-muted-foreground flex-shrink-0" />
                    <div className="flex-1 min-w-0">
                      <div className="text-sm font-medium truncate">{attachment.filename}</div>
                      <div className="text-xs text-muted-foreground">
                        {(attachment.size / 1024).toFixed(1)} KB
                      </div>
                    </div>
                  </div>
                ))}
              </div>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
