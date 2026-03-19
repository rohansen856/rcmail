# RCMail - Modern Email Client Frontend

A modern, full-featured email client built with Next.js 16, TypeScript, and Tailwind CSS. RCMail provides a clean, intuitive interface for managing emails with support for multiple mailboxes, compose, search, and settings.

## Features

- **Authentication**: Secure login/register with JWT tokens
- **Email Management**: 
  - View emails in multiple mailboxes (Inbox, Sent, Drafts, Archive, Spam, Trash)
  - Mark emails as read/unread
  - Star important emails
  - Archive or delete emails
  - Full email thread support
- **Compose**: Write and send emails with CC/BCC support
- **Search**: Full-text search across all emails
- **Settings**: Customize theme, notifications, and email signature
- **Responsive Design**: Works seamlessly on desktop and mobile devices
- **Dark Mode**: Full dark mode support with theme switching

## Architecture

### Frontend Stack
- **Framework**: Next.js 16 with App Router
- **Styling**: Tailwind CSS with shadcn/ui components
- **State Management**: Zustand for UI state, SWR for data fetching
- **Authentication**: JWT tokens stored in sessionStorage
- **HTTP Client**: Custom API client with automatic token handling

### Backend Integration
- **API Proxy**: Next.js API routes proxy requests to Rust backend
- **Authentication**: Bearer token-based auth with automatic 401 handling
- **Error Handling**: Comprehensive error handling and user feedback via toast notifications

## Setup Instructions

### Prerequisites
- Node.js 20+ and npm
- A running Rust backend server (default: http://localhost:8080)

### Installation

1. **Install dependencies**
   ```bash
   npm install
   ```

2. **Configure environment variables**
   ```bash
   cp .env.example .env.local
   ```
   
   Edit `.env.local` with your configuration:
   ```env
   NEXT_PUBLIC_API_URL=http://localhost:3000/api
   RUST_BACKEND_URL=http://localhost:8080
   NODE_ENV=development
   ```

3. **Start the development server**
   ```bash
   npm dev
   ```

4. **Open in browser**
   Navigate to http://localhost:3000

## API Integration

The frontend communicates with the Rust backend through Next.js API routes that act as proxies. This provides:

- **Security**: Backend URL is never exposed to the client
- **Flexibility**: Easy to add middleware, logging, or additional processing
- **Token Management**: Tokens are automatically included in request headers

### API Endpoints

#### Authentication
- `POST /api/auth/login` - Login with email/password
- `POST /api/auth/register` - Register new account
- `POST /api/auth/logout` - Logout and clear tokens

#### Emails
- `GET /api/emails?mailbox=inbox` - Fetch emails from a mailbox
- `GET /api/emails/[id]` - Get a single email
- `PATCH /api/emails/[id]` - Update email (mark read, star, etc.)
- `DELETE /api/emails/[id]` - Delete an email
- `POST /api/emails/send` - Send a new email

#### Search
- `GET /api/search?q=query` - Search emails

#### Settings
- `GET /api/settings` - Get user settings
- `PUT /api/settings` - Update user settings

## Authentication Flow

1. User enters credentials on login/register page
2. Frontend sends request to `/api/auth/login` or `/api/auth/register`
3. API route proxies to Rust backend
4. On success, tokens are stored in sessionStorage and cookies
5. Authorization header (`Bearer {token}`) is automatically added to all subsequent requests
6. On 401 response, user is redirected to login

## State Management

### Auth Store (Zustand)
```typescript
- user: User | null
- isAuthenticated: boolean
- setUser(user): void
- logout(): void
```

### UI Store (Zustand)
```typescript
- activeMailbox: string
- showCompose: boolean
- selectedEmails: Set<string>
- searchQuery: string
- showSettings: boolean
- sidebarOpen: boolean
```

### Email Store (Zustand)
```typescript
- composeDraft: EmailComposeDraft
- updateComposeDraft(draft): void
- resetComposeDraft(): void
```

## Data Fetching

The frontend uses SWR for data fetching with automatic caching and revalidation:

```typescript
const { data: emails, mutate } = useSWR(
  `/emails?mailbox=${mailbox}`,
  (url) => apiClient.get(url),
  { revalidateOnFocus: false }
);
```

## Styling

The project uses Tailwind CSS with design tokens defined in `globals.css`. All colors, spacing, and typography follow the design token system for consistency.

Key design tokens:
- Primary colors for actions and highlights
- Semantic colors for UI elements (background, foreground, muted, etc.)
- Border and spacing scales
- Dark mode support via CSS custom properties

## Error Handling

All API errors are caught and displayed to users via toast notifications:

```typescript
toast({
  title: 'Error',
  description: error.message || 'Something went wrong',
  variant: 'destructive',
});
```

## Browser Support

- Chrome/Edge 90+
- Firefox 88+
- Safari 14+

## Performance Optimizations

- **Code Splitting**: Routes are automatically split for faster initial load
- **Image Optimization**: Next.js automatic image optimization
- **SWR Caching**: Automatic deduplication of API requests
- **Middleware**: Route protection without full page reloads

## Development Tips

### Debugging API Calls
The API client logs all requests. Check browser console for details:
```typescript
console.log('API call starting:', url);
```

### Testing Authentication
Use the login/register pages to create test accounts. Tokens are stored in:
- sessionStorage: `access_token`, `refresh_token`
- Cookies: `access_token`, `refresh_token` (HttpOnly)

### Hot Reload
All changes to components and pages auto-reload via Next.js HMR. 

## Deployment

1. **Build for production**
   ```bash
   npm build
   ```

2. **Set environment variables** in your hosting platform
   - `RUST_BACKEND_URL`: Production backend URL
   - `NODE_ENV=production`

3. **Deploy to Vercel**
   ```bash
   vercel deploy
   ```

## Environment Variables

| Variable | Default | Description |
|----------|---------|-------------|
| `NEXT_PUBLIC_API_URL` | `http://localhost:3000/api` | Public API URL |
| `RUST_BACKEND_URL` | `http://localhost:8080` | Rust backend server URL |
| `NODE_ENV` | `development` | Environment (development/production) |

## License

MIT
