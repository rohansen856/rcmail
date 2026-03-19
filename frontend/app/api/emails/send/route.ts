import { NextRequest, NextResponse } from 'next/server';

async function getAuthHeader(request: NextRequest): Promise<string | null> {
  const authHeader = request.headers.get('authorization');
  if (authHeader) return authHeader;

  const token = request.cookies.get('access_token')?.value;
  return token ? `Bearer ${token}` : null;
}

export async function POST(request: NextRequest) {
  try {
    const authHeader = await getAuthHeader(request);
    if (!authHeader) {
      return NextResponse.json(
        { message: 'Unauthorized' },
        { status: 401 }
      );
    }

    const body = await request.json();
    const backendUrl = process.env.RUST_BACKEND_URL || 'http://localhost:8080';
    
    // The frontend sends { to, subject, body }.
    // Our backend requires creating a draft, setting content, then sending.
    // We will do that sequence here in the proxy.
    const createDraftRes = await fetch(`${backendUrl}/drafts`, {
      method: 'POST',
      headers: {
        'Authorization': authHeader,
        'Content-Type': 'application/json',
      },
    });
    
    if (!createDraftRes.ok) {
        return NextResponse.json(await createDraftRes.json(), { status: createDraftRes.status });
    }
    
    const draft = await createDraftRes.json();
    
    // We must send data in DraftPatch format
    const patchDraftRes = await fetch(`${backendUrl}/drafts/${draft.id}`, {
      method: 'PATCH',
      headers: {
        'Authorization': authHeader,
        'Content-Type': 'application/json',
      },
      body: JSON.stringify({
          subject: body.subject,
          text_body: body.body,
          to: body.to ? body.to : [],
          cc: [],
          bcc: []
      }),
    });
    
    if (!patchDraftRes.ok) {
        return NextResponse.json(await patchDraftRes.json(), { status: patchDraftRes.status });
    }
    
    // Now trigger send
    const response = await fetch(`${backendUrl}/drafts/${draft.id}/send`, {
      method: 'POST',
      headers: {
        'Authorization': authHeader,
        'Content-Type': 'application/json',
      },
      body: JSON.stringify(body),
    });

    if (!response.ok) {
      const error = await response.json();
      return NextResponse.json(error, { status: response.status });
    }

    const data = await response.json();
    return NextResponse.json(data);
  } catch (error) {
    console.error('Send email error:', error);
    return NextResponse.json(
      { message: 'Internal server error' },
      { status: 500 }
    );
  }
}
