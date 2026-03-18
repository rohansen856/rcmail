'use client';

import { useState, useEffect, useMemo } from 'react';
import useSWR from 'swr';
import { EmailList } from '@/components/email-list';
import { EmailDetail } from '@/components/email-detail';
import { apiClient } from '@/lib/api-client';
import { Email } from '@/lib/types';
import { useUIStore } from '@/lib/store';

export default function InboxPage() {
  const { activeMailbox, searchQuery } = useUIStore();
  const [selectedEmail, setSelectedEmail] = useState<Email | null>(null);

  // Fetch emails for active mailbox
  const { data: emails = [], isLoading, mutate } = useSWR(
    activeMailbox ? `/emails?mailbox=${activeMailbox}` : null,
    async (url) => {
      try {
        const response = await apiClient.get<{ emails: Email[] }>(url);
        return response.emails;
      } catch (error) {
        console.error('Error fetching emails:', error);
        return [];
      }
    },
    {
      revalidateOnFocus: false,
      revalidateOnReconnect: true,
      dedupingInterval: 60000,
    }
  );

  // Filter emails based on search query
  const filteredEmails = useMemo(() => {
    if (!searchQuery) return emails;
    const query = searchQuery.toLowerCase();
    return emails.filter((email) =>
      email.subject.toLowerCase().includes(query) ||
      email.from.toLowerCase().includes(query) ||
      email.from_name.toLowerCase().includes(query)
    );
  }, [emails, searchQuery]);

  // Clear selected email when mailbox changes
  useEffect(() => {
    setSelectedEmail(null);
  }, [activeMailbox]);

  if (selectedEmail) {
    return (
      <EmailDetail
        email={selectedEmail}
        onBack={() => setSelectedEmail(null)}
        onRefresh={() => mutate()}
      />
    );
  }

  return (
    <div className="h-full flex flex-col">
      <div className="bg-background border-b border-border px-6 py-4">
        <h1 className="text-2xl font-bold capitalize">{activeMailbox}</h1>
        <p className="text-sm text-muted-foreground">
          {filteredEmails.length} email{filteredEmails.length !== 1 ? 's' : ''}
        </p>
      </div>
      <div className="flex-1 overflow-auto">
        <EmailList
          emails={filteredEmails}
          onSelectEmail={setSelectedEmail}
          onRefresh={() => mutate()}
          isLoading={isLoading}
        />
      </div>
    </div>
  );
}
