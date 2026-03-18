'use client';

import { Search } from 'lucide-react';
import { Input } from '@/components/ui/input';
import { useUIStore } from '@/lib/store';

export function Header() {
  const { searchQuery, setSearchQuery } = useUIStore();

  return (
    <header className="hidden md:flex fixed top-0 right-0 left-64 z-30 h-14 bg-background border-b border-border items-center px-6 gap-4">
      <div className="flex-1 relative">
        <Search className="absolute left-3 top-1/2 -translate-y-1/2 h-4 w-4 text-muted-foreground" />
        <Input
          type="search"
          placeholder="Search emails..."
          className="pl-10 h-9 bg-muted border-0"
          value={searchQuery}
          onChange={(e) => setSearchQuery(e.target.value)}
        />
      </div>
    </header>
  );
}
