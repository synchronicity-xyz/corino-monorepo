import { NextRequest, NextResponse } from "next/server"

export async function POST(request: NextRequest) {
  try {
    const { endpoint } = await request.json()
    
    if (!endpoint) {
      return NextResponse.json({ error: "Endpoint is required" }, { status: 400 })
    }

    // Clean up the endpoint URL
    let baseUrl = endpoint.trim()
    if (baseUrl.endsWith("/")) {
      baseUrl = baseUrl.slice(0, -1)
    }

    const url = `${baseUrl}/quote`
    
    const response = await fetch(url, {
      method: "GET",
      headers: {
        "Content-Type": "application/json",
      },
    })

    if (!response.ok) {
      return NextResponse.json(
        { error: `Failed to fetch quote: ${response.status} ${response.statusText}` },
        { status: response.status }
      )
    }

    const data = await response.json()

    // Only return the quote string; enforce presence
    const quote = typeof data === "string" ? data : data?.quote
    if (!quote || typeof quote !== "string") {
      return NextResponse.json(
        { error: "Upstream did not return a 'quote' field" },
        { status: 502 }
      )
    }

    return NextResponse.json({ quote })
  } catch (err) {
    console.error("Fetch quote error:", err)
    return NextResponse.json(
      { error: err instanceof Error ? err.message : "Unknown error" },
      { status: 500 }
    )
  }
}
