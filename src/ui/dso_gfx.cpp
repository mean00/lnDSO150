/**
 * This is a little helper class to make menus easier
 * Just a wrapper on top of ili
 */
#include "dso_gfx.h"
#include "DSO_portBArbitrer.h"
#include "esprit.h"
#include "simpler9341.h"

#define FONT_SIZE_X 14
#define FONT_SIZE_Y 30

static ili9341 *tft = NULL;
extern DSO_portArbitrer *arbitrer;

#ifdef LN_ENABLE_RUST
extern "C"
{
    void rs_dso_gfx_set_text_color(int fg, int bg);
    void rs_dso_gfx_clear(int color);
    void rs_dso_gfx_clear_body(int color);
    void rs_dso_gfx_new_page(const char *title);
    void rs_dso_gfx_print_menu_title(const char *title);
    void rs_dso_gfx_subtitle(const char *title);
    void rs_dso_gfx_bottom_line(const char *text);
    void rs_dso_gfx_center(const char *text, int y);
    void rs_dso_gfx_markup(const char *text);
    void rs_dso_gfx_printxy(int x, int y, const char *text);
    void rs_dso_gfx_print_button(int x, int y, int w, const char *text, int fg, int bg, int r);
}
void DSO_GFX::init(ili9341 *i)
{
    tft = i;
}
void DSO_GFX::setSmallFont()
{
    if (tft)
        tft->setFontSize(ili9341::SmallFont);
}
void DSO_GFX::setBigFont(bool big)
{
    if (tft)
        tft->setFontSize(big ? ili9341::BigFont : ili9341::MediumFont);
}
void DSO_GFX::setTextColor(int fg, int bg)
{
    rs_dso_gfx_set_text_color(fg, bg);
}
void DSO_GFX::clear(int color)
{
    rs_dso_gfx_clear(color);
}
void DSO_GFX::clearBody(int color)
{
    rs_dso_gfx_clear_body(color);
}
void DSO_GFX::newPage(const char *title)
{
    rs_dso_gfx_new_page(title);
}
void DSO_GFX::printMenuTitle(const char *title)
{
    rs_dso_gfx_print_menu_title(title);
}
void DSO_GFX::subtitle(const char *title)
{
    rs_dso_gfx_subtitle(title);
}
void DSO_GFX::bottomLine(const char *text)
{
    rs_dso_gfx_bottom_line(text);
}
void DSO_GFX::center(const char *text, int y)
{
    rs_dso_gfx_center(text, y);
}
void DSO_GFX::markup(const char *text)
{
    rs_dso_gfx_markup(text);
}
void DSO_GFX::printxy(int x, int y, const char *text)
{
    rs_dso_gfx_printxy(x, y, text);
}
void DSO_GFX::printButton(int x, int y, int w, const char *text, int fg, int bg, int r)
{
    rs_dso_gfx_print_button(x, y, w, text, fg, bg, r);
}
#else
void DSO_GFX::init(ili9341 *i)
{
    tft = i;
}
class AutoLcd
{
  public:
    AutoLcd()
    {
        arbitrer->beginLCD();
    }
    ~AutoLcd()
    {
        arbitrer->endLCD();
    }
};
/**
 *
 */
static void charToPix(int x, int y, int &w, int &l)
{
    if (y < 0)
        l = 240 + FONT_SIZE_Y * y;
    else
        l = FONT_SIZE_Y * y + FONT_SIZE_Y;

    if (x < 0)
        w = 320 + FONT_SIZE_X * x;
    else
        w = FONT_SIZE_X * x;
}

/**
 *
 * @param array
 */
void DSO_GFX_markup(const char *t)
{
    bool inverted = false;
    while (1)
    {
        const char *next = strstr(t, "@");
        if (!next)
        {
            tft->print(t);
            tft->setTextColor(ILI_WHITE, ILI_BLACK);
            return;
        }
        // Else just print the part till the @
        if (next != t)
        {
            const char *c = t;
            for (; c < next; c++)
                tft->writeChar(*c);
        }
        t = next + 1;
        inverted = !inverted;
        if (inverted)
            tft->setTextColor(ILI_BLACK, ILI_WHITE);
        else
            tft->setTextColor(ILI_WHITE, ILI_BLACK);
    }
}
/**
 *
 * @param p
 * @param y
 */
void DSO_GFX_center(const char *p, int y)
{
    int colx, coly;
    colx = (320 - strlen(p) * FONT_SIZE_X) / 2;
    if (y < 0)
        coly = 240 + y * FONT_SIZE_Y;
    else
        coly = y * FONT_SIZE_Y;

    tft->setCursor(colx, coly);
    DSO_GFX_markup(p);
}
/**
 *
 * @param fg
 * @param bg
 */
void DSO_GFX::setTextColor(int fg, int bg)
{
    tft->setTextColor(fg, bg);
}
/**
 *
 * @param big
 */
void DSO_GFX::setBigFont(bool big)
{
    if (big)
        tft->setFontSize(ili9341::BigFont);
    else
        tft->setFontSize(ili9341::MediumFont);
}
/**
 *
 */
void DSO_GFX::setSmallFont()
{
    tft->setFontSize(ili9341::SmallFont);
}
/**
 *
 * @param array
 */
void DSO_GFX::printxy(int x, int y, const char *t)
{
    AutoLcd autolcd;
    int l, w;

    charToPix(x, y, w, l);
    tft->setCursor(w, l);
    DSO_GFX_markup(t);
}

/**
 *
 * @param array
 */
void DSO_GFX::printButton(int x, int y, int length, const char *t, int fg, int button, int bg)
{
    AutoLcd autolcd;
    int l, w;
    charToPix(x, y, w, l);
    l -= (FONT_SIZE_Y * 3) / 4;
    if (l < 0)
        l = 0;
    tft->centeredButton(w, l, length, FONT_SIZE_Y, t, fg, button, bg);
}
/**
 *
 * @param color
 */
void DSO_GFX::clear(int color)
{
    AutoLcd autolcd;
    tft->fillScreen(color);
}
/**
 *
 * @param color
 */
void DSO_GFX::clearBody(int color)
{
    AutoLcd autolcd;
    tft->square(color, 0, FONT_SIZE_Y + 8, 320, 240 - FONT_SIZE_Y * 3);
}
/**
 *
 * @param title
 */
void DSO_GFX::newPage(const char *title)
{
    AutoLcd autolcd;
    tft->fillScreen(ILI_BLACK);
    tft->square(ILI_WHITE, 0, 0, 320, FONT_SIZE_Y + 4);
    tft->setTextColor(ILI_BLACK, ILI_WHITE);
    DSO_GFX_center(title, 1);
    tft->setTextColor(ILI_WHITE, ILI_BLACK);
}

/**
 *
 * @param title
 */
void DSO_GFX::subtitle(const char *title)
{
    AutoLcd autolcd;
    DSO_GFX_center(title, FONT_SIZE_X * (2 + 1));
}

/**
 *
 * @param title
 */
void DSO_GFX::bottomLine(const char *title)
{
    AutoLcd autolcd;
    DSO_GFX_center(title, -1);
}
/**
 *
 * @param text
 */
void DSO_GFX::printMenuTitle(const char *text)
{
    AutoLcd autolcd;
    int fg, bg;
    tft->getTextColor(fg, bg);
    DSO_GFX::setTextColor(ILI_BLACK, ILI_BLUE);
    tft->square(ILI_BLUE, 0, 0 + 8, 320, FONT_SIZE_Y);
    DSO_GFX_center(text, 1);
    DSO_GFX::setTextColor(fg, bg);
}
/**
 *
 * @param text
 * @param line
 */
void DSO_GFX::center(const char *text, int line)
{
    AutoLcd autolcd;
    DSO_GFX_center(text, line);
}
/**
 *
 * @param t
 */
void DSO_GFX::markup(const char *t)
{
    DSO_GFX_markup(t);
}
#endif
// EOF
