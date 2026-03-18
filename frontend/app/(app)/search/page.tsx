'use client';

import { useEffect, useState } from 'react';
import useSWR from 'swr';
import { ArrowLeft, Mail, FileText } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { useRouter } from 'next/navigation';
import { apiClient } from '@/lib/api-client';
import { SearchResult } from '@/lib/types';

export default function SearchPage() {
  const router = useRouter();
  const [query, setQuery] = useState('');
  const [searchInput, setSearchInput] = useState('');

  const { data: results = [], isLoading } = useSWR(
    query ? `/search?q=${encodeURIComponent(query)}` : null,
    async (url) => {
      try {
        const response = await apiClient.get<{ results: SearchResult[] }>(url);
        return response.results;
      } catch (error) {
        console.error('Error searching:', error);
        return [];
      }
    }
  );

  const handleSearch = (e: React.FormEvent) => {
    e.preventDefault();
    setQuery(searchInput);
  };

  return (
    <div className="h-full flex flex-col">
      {/* Header with search box */}
      <div className="bg-background border-b border-border p-6">
        <div className="flex items-center gap-4 mb-6">
          <Button variant="ghost" size="icon" onClick={() => router.back()}>
            <ArrowLeft className="h-5 w-5" />
          </Button>
          <h1 className="text-2xl font-bold">Search</h1>
        </div>

        <form onSubmit={handleSearch}>
          <Input
            type="search"
            placeholder="Search emails..."
            className="h-10"
            value={searchInput}
            onChange={(e) => setSearchInput(e.target.value)}
            autoFocus
          />
        </form>
      </div>

      {/* Results */}
      <div className="flex-1 overflow-auto">
        {query && isLoading && (
          <div className="flex items-center justify-center h-full">
            <div className="text-muted-foreground">Searching...</div>
          </div>
        )}

        {query && !isLoading && results.length === 0 && (
          <div className="flex items-center justify-center h-full text-muted-foreground">
            <div className="text-center">
              <div className="text-5xl mb-4">🔍</div>
              <p>No results found for "{query}"</p>
            </div>
          </div>
        )}

        {results.length > 0 && (
          <div className="space-y-0">
            {results.map((result) => (
              <button
                key={result.id}
                onClick={() => {
                  // In a real app, this would navigate to the email detail
                  // For now, just show the result
                }}
                className="w-full px-6 py-4 border-b border-border hover:bg-muted transition-colors text-left"
              >
                <div className="flex items-start gap-4">
                  <div className="flex-shrink-0 mt-1">
                    {result.type === 'email' ? (
                      <Mail className="h-5 w-5 text-primary" />
                    ) : (
                      <FileText className="h-5 w-5 text-muted-foreground" />
                    )}
                  </div>
                  <div className="flex-1 min-w-0">
                    <div className="font-medium truncate">{result.subject}</div>
                    <div className="text-sm text-muted-foreground truncate">
                      {result.preview}
                    </div>
                    <div className="text-xs text-muted-foreground mt-1">
                      {result.from} • {new Date(result.timestamp * 1000).toLocaleDateString()}
                    </div>
                  </div>
                </div>
              </button>
            ))}
          </div>
        )}

        {!query && (
          <div className="flex items-center justify-center h-full text-muted-foreground">
            <div className="text-center">
              <div className="text-5xl mb-4">🔍</div>
              <p>Enter a search query to find emails</p>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
