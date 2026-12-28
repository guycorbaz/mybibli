# mybibli v1.33.0 — scan with a camera, and magazines too

**Upgrade impact:** no migration, no new environment variable, no new mount. **Look in the Trash first, see below.** Back up (*Admin → Backups → Back up now*), then `docker compose pull && docker compose up -d`.

## Before upgrading: look in the Trash

The nightly purge of the Trash failed as soon as one title still had an author, a series or a label, so old items stayed there ([#853](https://github.com/guycorbaz/mybibli/issues/853)). It works again. **From the first start of this version, what has been in the Trash for more than 30 days is deleted for good, covers included.** Restore first what you want to keep (*Admin → Trash*). A volume with a loan on record stays in the Trash, and its title too.

## New

- **Scan with a camera** ([#825](https://github.com/guycorbaz/mybibli/issues/825)). A *Camera* button next to each scan field reads barcodes with a phone or a webcam. Browsers only allow it over HTTPS (or on `localhost`); without it, the button is not shown. The USB scanner works as before. Thank you to [@Baronvonbonbon](https://github.com/Baronvonbonbon), who contributed it.
- **Magazines** ([#828](https://github.com/guycorbaz/mybibli/issues/828)). Scanning the barcode of a magazine (977…) used to fail. It now creates its title, named by the BnF when it knows the magazine. All issues share one number: when the magazine is already in your catalogue, mybibli asks which issue it is.

## Fixes

- **The result of a scan is shown** ([#828](https://github.com/guycorbaz/mybibli/issues/828)). "Fetching metadata…" is replaced by the result, found or not, at your next action on the catalog page. It never was.
- **A bulk run only fills what is empty** ([#851](https://github.com/guycorbaz/mybibli/issues/851)). *Backfill metadata from libraries* and *Re-fetch missing covers* could replace a title, a publisher or a cover you already had. They no longer do, and a cover whose file is gone is downloaded again. *Re-download metadata*, on a title's page, still replaces the values of a book.
- **Delete permanently** ([#853](https://github.com/guycorbaz/mybibli/issues/853)) refuses a title with a volume back in use, instead of deleting that volume too. It also refuses an item with a loan on record.
- **Metadata retries** survive a database outage ([#643](https://github.com/guycorbaz/mybibli/issues/643)).
- **Series proposals** ([#628](https://github.com/guycorbaz/mybibli/issues/628)): emptying the total of a closed series is refused with a message, and two proposals can no longer give the same name to two series.
- The keyboard shortcuts window opens in the centre ([#850](https://github.com/guycorbaz/mybibli/issues/850)), and the language stored on your account is used again when the browser has no language cookie.

## Documentation

Manual (EN + FR): scanning with a camera, magazines, lost covers, and *What's new in 1.33.0* in chapter 8. The PDFs are attached to this release.
