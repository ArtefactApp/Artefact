# Offline Serbian text recognition

In Settings → Reading → Text recognition language, choose **Import language file**. Use the official Tesseract fast model for the script used in the document:

- [Serbian Cyrillic (srp.traineddata)](https://raw.githubusercontent.com/tesseract-ocr/tessdata_fast/87416418657359cb625c412a48b6e1d6d41c29bd/srp.traineddata)
- [Serbian Latin (srp_latn.traineddata)](https://raw.githubusercontent.com/tesseract-ocr/tessdata_fast/87416418657359cb625c412a48b6e1d6d41c29bd/srp_latn.traineddata)

Transfer the file to the phone or download it in a browser, then select it in Android's file picker. Artefact checks its contents against the supported model's SHA-256 digest and copies it to private storage. These two fast models are the supported imports for this release. No account or network connection is needed to run OCR.

Importing a model makes it the default for new scans. The same Settings panel lets you switch the default back to English or remove a model. In an existing scanned PDF, use **Recognize text** and choose the language of this document. The recognition result can be undone. Pages that already contain text are skipped, so use an original image-only scan if a previous OCR pass already added incorrect text.

## Checking a build

1. With no imported models, use Recognize text on an English scan.
2. Import both files. Open a fresh image-only scan in each script, choose its language, recognize, save, close and reopen. Search and copy words containing Љ, Ђ, Њ, Č, Ć or Đ. Check their selection boxes against the scanned words.
3. Run recognition again on the saved result and check that text is not duplicated. Try a rotated page and a file whose permissions prohibit modification.
4. Create a scan with the default set to Serbian. Remove the selected model and verify new scans use English. Try importing an unrelated or truncated file and check that the installed models are still available.
