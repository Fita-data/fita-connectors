# Roadmap

Experimental: none of this is part of fita 0.1.

## Now
- [x] `airbyte-protocol` crate with message types, serialization and a runner
- [x] `connector-doctor` and `mock-source`
- [x] `source-excel-multisheet`: a new full refresh reads everything again, states count their records, stream status, resumable streams
- [ ] `source-excel-multisheet` packaging for `connector-doctor`: README, Dockerfile, metadata.yaml (needs the image name and registry)

## When fita runs connectors
- [ ] `source-fixed-width` with a column layout file
- [ ] `source-sap-s4hana` read for Business Partner, suppliers and materials
- [ ] Container images for every connector

## Later
- [ ] Write support in `source-sap-s4hana` for approved corrections
- [ ] Salesforce extension with duplicate warning on create
- [ ] Dynamics 365 extension with duplicate warning on create
