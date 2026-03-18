'use client';

import { useEffect } from 'react';
import { useRouter } from 'next/navigation';
import { Sidebar } from '@/components/sidebar';
import { Header } from '@/components/header';
import { ComposeModal } from '@/components/compose-modal';
import { useAuthStore } from '@/lib/store';
import { apiClient } from '@/lib/api-client';

export default function AppLayout({
  children,
}: {
  children: React.ReactNode;
}) {
  const router = useRouter();
  const { user, setUser } = useAuthStore();

  useEffect(() => {
    // Check if user is authenticated
    const token = sessionStorage.getItem('access_token');
    if (!token && !user) {
      router.push('/auth/login');
    }
  }, [router, user]);

  return (
    <div className="flex h-screen bg-background">
      <Sidebar />
      <div className="flex-1 flex flex-col md:ml-0">
        <Header />
        <main className="flex-1 overflow-auto md:mt-14 md:ml-64">
          {children}
        </main>
      </div>
      <ComposeModal />
    </div>
  );
}
