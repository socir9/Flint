# Screen latency repair candidate

Removed monitor placeholder over a live frame. Receiver statistics run separately from frame conversion; track cancellation stops both workers. Desktop presents each new frame once at a 16ms polling interval instead of repeatedly copying a full screen every 50ms. Android scales only the UI thumbnail before GPU readback; the encoder retains the original source.

## Test Evidence

Focused acceptance and release compilation are pending. No runtime success or publication claimed yet.
