import { NextRequest, NextResponse } from 'next/server';

export async function POST(request: NextRequest) {
  try {
    const result = NextResponse.json({ message: 'Logged out successfully' });
    
    // Clear tokens from cookies
    result.cookies.delete('access_token');
    result.cookies.delete('refresh_token');

    return result;
  } catch (error) {
    console.error('Logout error:', error);
    return NextResponse.json(
      { message: 'Internal server error' },
      { status: 500 }
    );
  }
}
