"""Fullscreen SDL game loop. A moves the player, Ctrl+C changes its color."""

import pygame

pygame.display.init()
screen = pygame.display.set_mode((0, 0), pygame.FULLSCREEN)
pygame.key.stop_text_input()
clock = pygame.time.Clock()
x = screen.get_width() // 2
color = "orange"
pygame.display.set_caption("Keyboard probe []")
while True:
    for event in pygame.event.get():
        if event.type == pygame.QUIT:
            raise SystemExit
        if event.type == pygame.KEYDOWN:
            if event.key == pygame.K_a:
                x -= 40
            elif event.key == pygame.K_c and event.mod & pygame.KMOD_CTRL:
                color = "cyan"
        if event.type == pygame.KEYUP:
            moved = screen.get_width() // 2 - x
            pygame.display.set_caption(f"Keyboard probe [{moved}-{color}]")
    screen.fill("#182038")
    pygame.draw.circle(screen, color, (x, screen.get_height() // 3), 32)
    pygame.display.flip()
    clock.tick(60)
