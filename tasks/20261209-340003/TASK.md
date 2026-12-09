# Order count in venue::Level

- STATUS: OPEN
- PRIORITY: 70

venue v0.4.0 adds orders: Option<u32> to Level (decision D1);
venue_deribit sets None; all pins move together. Then adapters can
carry order counts through venue::MarketEvent::Book.
