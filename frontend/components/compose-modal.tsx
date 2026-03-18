'use client';

import { useState } from 'react';
import { X, Send } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Dialog, DialogContent, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { useUIStore, useEmailStore } from '@/lib/store';
import { apiClient } from '@/lib/api-client';
import { useToast } from '@/hooks/use-toast';

export function ComposeModal() {
  const { toast } = useToast();
  const { showCompose, setShowCompose } = useUIStore();
  const { composeDraft, updateComposeDraft, resetComposeDraft } = useEmailStore();
  const [sending, setSending] = useState(false);

  const handleSend = async () => {
    if (!composeDraft.to.length || !composeDraft.subject) {
      toast({
        title: 'Error',
        description: 'Please fill in recipient and subject',
        variant: 'destructive',
      });
      return;
    }

    setSending(true);
    try {
      await apiClient.post('/emails/send', composeDraft);
      toast({
        title: 'Success',
        description: 'Email sent successfully',
      });
      resetComposeDraft();
      setShowCompose(false);
    } catch (error: any) {
      toast({
        title: 'Error',
        description: error.message || 'Failed to send email',
        variant: 'destructive',
      });
    } finally {
      setSending(false);
    }
  };

  const handleClose = () => {
    resetComposeDraft();
    setShowCompose(false);
  };

  return (
    <Dialog open={showCompose} onOpenChange={setShowCompose}>
      <DialogContent className="sm:max-w-2xl max-h-[90vh] overflow-y-auto">
        <DialogHeader className="flex flex-row items-center justify-between space-y-0">
          <DialogTitle>New Message</DialogTitle>
          <Button
            variant="ghost"
            size="icon"
            onClick={handleClose}
          >
            <X className="h-4 w-4" />
          </Button>
        </DialogHeader>

        <div className="space-y-4">
          <div className="space-y-2">
            <label className="text-sm font-medium">To</label>
            <Input
              placeholder="recipient@example.com"
              value={composeDraft.to.join(', ')}
              onChange={(e) => updateComposeDraft({
                to: e.target.value.split(',').map(s => s.trim()).filter(Boolean),
              })}
            />
          </div>

          <div className="space-y-2">
            <label className="text-sm font-medium">Cc</label>
            <Input
              placeholder="cc@example.com"
              value={composeDraft.cc.join(', ')}
              onChange={(e) => updateComposeDraft({
                cc: e.target.value.split(',').map(s => s.trim()).filter(Boolean),
              })}
            />
          </div>

          <div className="space-y-2">
            <label className="text-sm font-medium">Bcc</label>
            <Input
              placeholder="bcc@example.com"
              value={composeDraft.bcc.join(', ')}
              onChange={(e) => updateComposeDraft({
                bcc: e.target.value.split(',').map(s => s.trim()).filter(Boolean),
              })}
            />
          </div>

          <div className="space-y-2">
            <label className="text-sm font-medium">Subject</label>
            <Input
              placeholder="Email subject"
              value={composeDraft.subject}
              onChange={(e) => updateComposeDraft({ subject: e.target.value })}
            />
          </div>

          <div className="space-y-2">
            <label className="text-sm font-medium">Body</label>
            <textarea
              placeholder="Write your message here..."
              className="w-full h-64 p-3 border border-border rounded-lg bg-background text-foreground placeholder-muted-foreground resize-none focus:outline-none focus:ring-2 focus:ring-primary"
              value={composeDraft.body}
              onChange={(e) => updateComposeDraft({ body: e.target.value })}
            />
          </div>

          <div className="flex gap-2 justify-end border-t border-border pt-4">
            <Button
              variant="outline"
              onClick={handleClose}
            >
              Discard
            </Button>
            <Button
              onClick={handleSend}
              disabled={sending}
            >
              <Send className="h-4 w-4 mr-2" />
              {sending ? 'Sending...' : 'Send'}
            </Button>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  );
}
