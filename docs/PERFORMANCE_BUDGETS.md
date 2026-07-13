# Performance budgets

Target cold renderer usable state <3s on reference hardware; interaction feedback <100ms; scrolling 60fps target; initial JS budget <500 KiB gzip per route (review exceptions); image/audio upload progress visible within 250ms. Profile before optimizing; no unbounded event/message caches.
