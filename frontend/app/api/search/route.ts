import { NextRequest, NextResponse } from 'next/server';

async function getAuthHeader(request: NextRequest): Promise<string | null> {
  const authHeader = request.headers.get('authorization');
  if (authHeader) return authHeader;

  const token = request.cookies.get('access_token')?.value;
  return token ? `Bearer ${token}` : null;
}

export async function GET(request: NextRequest) {
  try {
    const authHeader = await getAuthHeader(request);
    if (!authHeader) {
      return NextResponse.json(
        { message: 'Unauthorized' },
        { status: 401 }
      );
    }

    const { searchParams } = new URL(request.url);
    const q = searchParams.get('q') || '';
    const mailbox = searchParams.get('mailbox') || 'inbox';

    const backendUrl = process.env.RUST_BACKEND_URL || 'http://localhost:8080';
    const response = await fetch(`${backendUrl}/search?q=${encodeURIComponent(q)}&mailbox=${mailbox}`, {
      method: 'GET',
      headers: {
        'Authorization': authHeader,
        'Content-Type': 'application/json',
      },
    });

    if (!response.ok) {
      if (response.status === 401) {
        return NextResponse.json(
          { message: 'Unauthorized' },
          { status: 401 }
        );
      }
      const error = await response.json();
      return NextResponse.json(error, { status: response.status });
    }

    const data = await response.json();
    return NextResponse.json(data);
  } catch (error) {
    console.error('Search error:', error);
    return NextResponse.json(
      { message: 'Internal server error' },
      { status: 500 }
    );
  }
}
